//! [059A-N S2] Split mecánico de `runtime.rs`: capa de llamada LLM y ejecución de
//! tools del bucle principal (`llm_llamada`, `ejecutar_tool`). Movimiento puro.

use std::sync::{Arc, Mutex};

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use serde_json::Value;

use crate::error::{Error, Result};
use crate::evento::AgenteEvento;
use crate::guardas::GuardaChanting;
use crate::hooks::EventoHook;
use crate::llm::{AiChatOptions, AiMessage, AiToolCall};
use crate::ports::AccionAuditable;
use crate::tool::AgentToolContext;

use super::{wrap_up_instruccion, AgentRuntime};
use crate::nucleo::llm::SalidasVivo;

/// [129A-2] Emisión throttled de texto en vivo hacia `tx` (el `Token` por
/// delta que faltaba: antes el único `Token` salía completo al final).
/// `try_send` nunca bloquea ni cancela: si el canal está lleno el fragmento
/// vuelve al búfer y se reintenta en el siguiente delta; lo que quede sin
/// enviar viaja en la cola del cierre (`gestionar_respuesta_final`), así que
/// `enviados` dice exactamente qué prefijo del contenido total ya salió.
pub(crate) struct EmisorVivo {
    bufer: String,
    ultimo_envio: std::time::Instant,
    /// Bytes del contenido total ya entregados como `Token` en vivo.
    pub(crate) enviados: usize,
}

/// Intervalo mínimo entre eventos `Token` en vivo (~25/s, como hermes).
const INTERVALO_VIVO_MS: u128 = 40;
/// Tamaño que fuerza un envío aunque no haya pasado el intervalo.
const UMBRAL_VIVO_CHARS: usize = 240;

impl EmisorVivo {    pub(crate) fn nuevo() -> Self {
        Self {
            bufer: String::new(),
            ultimo_envio: std::time::Instant::now(),
            enviados: 0,
        }
    }

    pub(crate) fn empujar(&mut self, fragmento: &str, tx: &Sender<AgenteEvento>) {
        self.bufer.push_str(fragmento);
        if self.bufer.len() >= UMBRAL_VIVO_CHARS
            || self.ultimo_envio.elapsed().as_millis() >= INTERVALO_VIVO_MS
        {
            self.volcar(tx);
        }
    }

    /// Envía el búfer como `Token` en vivo. Si el canal está lleno, el texto
    /// vuelve al búfer (vacío tras el `take`) para reintentarlo o enviarlo
    /// al cierre: NUNCA se pierde texto por emitir en vivo. Si el consumidor
    /// se fue, se suelta (el cierre también fallará en silencio).
    fn volcar(&mut self, tx: &Sender<AgenteEvento>) {
        let texto = std::mem::take(&mut self.bufer);
        let n = texto.len();
        match tx.try_send(AgenteEvento::Token { texto }) {
            Ok(()) => {
                self.enviados += n;
                self.ultimo_envio = std::time::Instant::now();
            }
            Err(tokio::sync::mpsc::error::TrySendError::Full(AgenteEvento::Token { texto })) => {
                self.bufer = texto;
            }
            Err(_) => {}
        }
    }
}

/// [20-09-2026] Parámetros de una llamada LLM del runtime (agrupa lo que
/// antes eran posicionales para que el threading de sesión no añada un
/// séptimo parámetro a `llm_llamada`, techo de clippy). `sesion` = id
/// estable que viaja como `sesion_externa` al transporte (el dialecto
/// Responses de OpenCode Go lo exige como header `x-opencode-session` para
/// enrutar + cachear; el resto de proveedores lo ignora): el turno pasa su
/// `conversacion_id`, el subagente su `turno_id`. `None` = el transporte
/// genera un UUID por llamada (válido, sin caché entre rondas).
pub(crate) struct LlamadaLlm<'a> {
    pub mensajes: &'a [AiMessage],
    pub schemas: &'a [Value],
    pub on_token: &'a mut (dyn FnMut(&str) -> bool + Send),
    pub on_razonamiento: &'a mut (dyn FnMut(&str) + Send),
    pub tx: &'a Sender<AgenteEvento>,
    pub en_vivo: bool,
    pub sesion: Option<Uuid>,
}

/// Resultado de una llamada al LLM del runtime: tool calls propuestas,
/// razonamiento, prefijo ya emitido en vivo y tokens consumidos (para que el
/// turno acumule su uso total real en el `Usage` de cierre y la auditoría).
pub(crate) struct RespuestaLlm {
    pub tool_calls: Vec<AiToolCall>,
    pub razonamiento: String,
    pub enviados_vivo: usize,
    pub tokens_prompt: u32,
    pub tokens_complecion: u32,
}

/// [25-12-2026] Texto de cierre cuando el wrap-up no devuelve contenido.
pub(crate) const WRAP_UP_SIN_RESUMEN: &str =
    "El turno agotó el límite de pasos sin que el modelo devolviera un resumen de cierre.";

/// [25-12-2026] El wrap-up siempre deja respuesta final: usa el texto del
/// modelo si llegó y, si no, un aviso explícito del límite de pasos.
pub(crate) fn texto_cierre_wrap_up(contenido: &str) -> String {
    if contenido.trim().is_empty() {
        WRAP_UP_SIN_RESUMEN.to_string()
    } else {
        contenido.to_string()
    }
}

fn registrar_chanting(chanting: &Mutex<Option<String>>, origen: &str, motivo: String) {
    if let Ok(mut aviso) = chanting.lock() {
        *aviso = Some(format!("{origen}: {motivo}"));
    }
}

fn leer_chanting(chanting: &Mutex<Option<String>>) -> Option<String> {
    chanting.lock().ok().and_then(|aviso| aviso.clone())
}

async fn error_chanting(tx: &Sender<AgenteEvento>, motivo: String) -> Error {
    let mensaje = format!("chanting detectado: {motivo}");
    let _ = tx
        .send(AgenteEvento::Error {
            mensaje: mensaje.clone(),
            retryable: false,
        })
        .await;
    Error::Proveedor {
        detalle: mensaje,
        causa: None,
    }
}

impl AgentRuntime {
    /// Llamada LLM sin devolver el uso: la usa el subagente (su uso viaja en
    /// los eventos `Usage` por llamada, no en el total del turno padre).
    pub(crate) async fn llm_llamada(&self, llamada: LlamadaLlm<'_>) -> Result<(Vec<AiToolCall>, String, usize)> {
        let r = self.llm_llamada_con_uso(llamada).await?;
        Ok((r.tool_calls, r.razonamiento, r.enviados_vivo))
    }

    /// Llamada LLM devolviendo también los tokens consumidos: el turno los
    /// acumula para emitir un `Usage` de cierre con el total real.
    pub(crate) async fn llm_llamada_con_uso(&self, llamada: LlamadaLlm<'_>) -> Result<RespuestaLlm> {
        let LlamadaLlm {
            mensajes,
            schemas,
            on_token,
            on_razonamiento,
            tx,
            en_vivo,
            sesion,
        } = llamada;
        /* [129A-2] El turno principal (`en_vivo`) emite el texto como `Token`
         * throttled durante el stream; cierre, wrap-up e hijos van en batch
         * como siempre (`vivo` queda vacío y `enviados` es 0). El tercer
         * elemento dice qué prefijo del contenido total ya salió en vivo para
         * que el cierre solo envíe la cola (sin duplicados). */
        let mut vivo = EmisorVivo::nuevo();
        let mut guarda_texto = GuardaChanting::nuevo();
        let mut guarda_razonamiento = GuardaChanting::nuevo();
        let chanting: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let chanting_texto = Arc::clone(&chanting);
        let mut con_vivo = |fragmento: &str| -> bool {
            if let Some(motivo) = guarda_texto.empujar(fragmento) {
                registrar_chanting(&chanting_texto, "texto", motivo);
                return false;
            }
            if en_vivo {
                vivo.empujar(fragmento, tx);
            }
            on_token(fragmento)
        };
        let chanting_razonamiento = Arc::clone(&chanting);
        let mut con_razonamiento = |fragmento: &str| -> bool {
            if let Some(motivo) = guarda_razonamiento.empujar(fragmento) {
                registrar_chanting(&chanting_razonamiento, "razonamiento", motivo);
                return false;
            }
            on_razonamiento(fragmento);
            true
        };
        let salidas = SalidasVivo {
            token: &mut con_vivo,
            razonamiento: &mut con_razonamiento,
        };
        let resultado = self
            .puertos
            .llm
            .enviar_chat_stream(
                mensajes.to_vec(),
                &self.turno_config.provider,
                &self.turno_config.modelo,
                AiChatOptions {
                    temperature: self.turno_config.temperatura,
                    reasoning_effort: self.turno_config.nivel_razonamiento.clone(),
                    /* [20-09-2026] Sesión estable por conversación para el
                     * dialecto Responses (header `x-opencode-session`); el
                     * resto de proveedores la ignora. */
                    sesion_externa: sesion.map(|id| id.to_string()),
                },
                schemas.to_vec(),
                salidas,
            )
            .await;
        if let Some(motivo) = leer_chanting(&chanting) {
            return Err(error_chanting(tx, motivo).await);
        }
        let resultado = resultado?;
        /* [02-09-2026] El resultado del stream lleva el provider/modelo REAL
         * tras resolver la cadena de fallback (enviar_chat_stream devuelve el
         * primer candidato que respondió, no el solicitado). Se propagan en el
         * evento Usage para que el front muestre qué modelo respondió de
         * verdad (puede saltar de commandcode a glory/deepseek, etc.). */
        let _ = tx
            .send(AgenteEvento::Usage {
                tokens_prompt: resultado.tokens_prompt,
                tokens_complecion: resultado.tokens_complecion,
                ocupacion_pct: None,
                provider: Some(resultado.provider.clone()),
                modelo: Some(resultado.modelo.clone()),
            })
            .await;
        if resultado.tokens_cache > 0 {
            let _ = tx
                .send(AgenteEvento::UsageCache {
                    tokens_cache: resultado.tokens_cache,
                })
                .await;
        }
        /* [129A-1] El pensamiento no fluye por `on_token`: se emite una vez,
         * completo, para pintarlo como summary. Sin razonamiento no hay
         * evento y nada cambia en la UI. */
        if !resultado.razonamiento.trim().is_empty() {
            let _ = tx
                .send(AgenteEvento::Razonamiento {
                    texto: resultado.razonamiento.clone(),
                })
                .await;
        }
        Ok(RespuestaLlm {
            tool_calls: resultado.tool_calls,
            razonamiento: resultado.razonamiento,
            enviados_vivo: vivo.enviados,
            tokens_prompt: resultado.tokens_prompt,
            tokens_complecion: resultado.tokens_complecion,
        })
    }

    /// [059A-S3] Wrap-up por límite de pasos: una última llamada SIN tools pide
    /// el resumen de cierre (hecho / pendiente / siguiente paso) cuando el
    /// turno agotó `max_turns` sin respuesta final. Vive aquí (no en
    /// `turno/mod.rs`) para no superar el tope de 500 líneas efectivas por
    /// servicio. Si el proveedor devuelve contenido vacío, se usa el aviso
    /// explícito del límite de pasos: el turno nunca queda sin respuesta.
    pub(crate) async fn cierre_wrap_up(
        &self,
        estado: &mut super::turno::EstadoTurno,
        tokens_prompt_total: &mut u32,
        tokens_complecion_total: &mut u32,
        tx: &Sender<AgenteEvento>,
    ) -> Result<()> {
        if estado.respuesta_final.is_some() || tx.is_closed() {
            return Ok(());
        }
        let mut mensajes_cierre = estado.mensajes.clone();
        mensajes_cierre.push(AiMessage::texto("system", wrap_up_instruccion()));
        let mut ultimo_contenido = String::new();
        let mut on_token = |texto: &str| -> bool {
            ultimo_contenido.push_str(texto);
            !tx.is_closed()
        };
        /* [129A-2] El cierre va en batch (sin vivo): un `Token` al final. */
        let mut sin_razonamiento_vivo = |_: &str| {};
        let resultado = self
            .llm_llamada_con_uso(LlamadaLlm {
                mensajes: &mensajes_cierre,
                schemas: &[],
                on_token: &mut on_token,
                on_razonamiento: &mut sin_razonamiento_vivo,
                tx,
                en_vivo: false,
                sesion: Some(estado.sesion_llm),
            })
            .await?;
        *tokens_prompt_total += resultado.tokens_prompt;
        *tokens_complecion_total += resultado.tokens_complecion;
        /* [129A-1] El cierre también razona: se conserva con el resto del
         * turno (el evento en vivo ya salió por `tx`). */
        estado.guardar_razonamiento(resultado.razonamiento);
        /* [25-12-2026] El wrap-up corre sin tools: si el proveedor devuelve
         * tool_calls espurios o contenido vacío, el cierre no se descarta.
         * Siempre hay respuesta final (texto del modelo o aviso de límite). */
        let texto = texto_cierre_wrap_up(&ultimo_contenido);
        let _ = tx
            .send(AgenteEvento::Token {
                texto: texto.clone(),
            })
            .await;
        estado.respuesta_final = Some(texto);
        Ok(())
    }

    /// [V28] Contenido real de un `file_write`/`file_patch` exitoso para el
    /// análisis en memoria de `sentinela-core` (None si no aplica).
    pub(crate) fn contenido_escrito(&self, call: &AiToolCall) -> Option<(String, String)> {
        let ruta = call.argumentos.get("ruta")?.as_str()?.to_owned();
        match call.nombre.as_str() {
            "file_write" => {
                let contenido = call.argumentos.get("contenido")?.as_str()?.to_owned();
                Some((ruta, contenido))
            }
            "file_patch" => {
                let sandbox = self.registry.sandbox()?;
                let (contenido, _) = sandbox
                    .leer(&ruta, crate::sandbox::FileSystemPolicy::MAX_LECTURA_BYTES)
                    .ok()?;
                Some((ruta, contenido))
            }
            _ => None,
        }
    }

    /// [V28] Registra el contenido real de un `file_write`/`file_patch`
    /// exitoso para el aviso opcional `Pre-Done` (no registra propuestas de
    /// modo plan, que no tocan disco).
    pub(crate) fn registrar_archivo_tocado(
        &self,
        estado: &mut super::turno::EstadoTurno,
        call: &AiToolCall,
    ) {
        if !matches!(call.nombre.as_str(), "file_write" | "file_patch") {
            return;
        }
        let propuesta = estado.mensajes.last().is_some_and(|m| {
            matches!(&m.content, Value::String(s) if s.contains("PROPUESTA (modo plan)"))
        });
        if propuesta {
            return;
        }
        if let Some((ruta, contenido)) = self.contenido_escrito(call) {
            estado.archivos_tocados.insert(ruta, contenido);
        }
    }

    /// [V28] PreToolUse de sentinela-core: devuelve el resultado de bloqueo
    /// listo para el modelo, o `None` si el comando no aplica/se permite.
    fn bloqueo_sentinela_comando(&self, call: &AiToolCall) -> Option<crate::tool::AgentToolResult> {
        if call.nombre != "comando" {
            return None;
        }
        let comando = call.argumentos.get("comando")?.as_str()?;
        let bloqueo = self.turno_config.sentinela.evaluar_comando(comando)?;
        Some(crate::tool::AgentToolResult {
            ok: false,
            contenido: format!(
                "[comando BLOQUEADO POR SENTINELA] {}. Sugerencia: {}",
                bloqueo.motivo, bloqueo.sugerencia
            ),
            resumen: "bloqueado_por_sentinela".into(),
            diff: None,
            evento_extra: None,
            consola_id: None,
        })
    }

    /// [V28] PostToolUse de sentinela-core (opt-in): añade al resultado que ve
    /// el modelo los hallazgos del archivo recién escrito/parcheado.
    /// [V64] Solo las líneas tocadas por el cambio, sin repetir hallazgos ya
    /// mostrados en el turno; lo visto que ya no está cuenta como resuelto.
    fn aplicar_sentinela_post_tool(
        &self,
        call: &AiToolCall,
        resultado: &mut crate::tool::AgentToolResult,
    ) {
        let config = &self.turno_config.sentinela;
        if !config.habilitada || !config.analizar_escrituras {
            return;
        }
        if resultado.resumen.starts_with("propuesta") {
            return;
        }
        let Some((ruta, contenido)) = self.contenido_escrito(call) else {
            return;
        };
        // Diff ausente = contenido idéntico al previo: nada nuevo que revisar.
        let tocadas = match resultado.diff.as_deref() {
            None => Some(std::collections::HashSet::new()),
            Some(diff) => crate::sentinela::lineas_tocadas(diff),
        };
        let aviso = {
            let mut turno = self
                .sentinela_turno
                .lock()
                .unwrap_or_else(|p| p.into_inner());
            config.analizar_archivo_con(&ruta, &contenido, tocadas.as_ref(), &mut turno)
        };
        let Some(aviso) = aviso else { return };
        if aviso.mostrados > 0 || aviso.resueltos > 0 {
            self.telemetria()
                .registrar_sentinela_hallazgos(aviso.mostrados, aviso.resueltos);
        }
        if aviso.texto.trim().is_empty() {
            return;
        }
        resultado.contenido.push_str("\n\n[sentinela] Hallazgos en '");
        resultado.contenido.push_str(&ruta);
        resultado.contenido.push_str("':\n");
        resultado.contenido.push_str(&aviso.texto);
    }

    /// [V28] Pre-Done opcional de sentinela-core: si el turno tocó archivos y
    /// quedan hallazgos, los anexa a la respuesta final (y los emite si el
    /// cliente sigue conectado). No bloquea el cierre ni hace otra llamada LLM.
    pub(crate) async fn aplicar_sentinela_pre_done(
        &self,
        estado: &mut super::turno::EstadoTurno,
        tx: &Sender<AgenteEvento>,
    ) {
        let config = &self.turno_config.sentinela;
        if !config.habilitada || !config.pre_done || estado.archivos_tocados.is_empty() {
            return;
        }
        let archivos: Vec<(String, String)> = estado
            .archivos_tocados
            .iter()
            .map(|(ruta, contenido)| (ruta.clone(), contenido.clone()))
            .collect();
        let Some(texto) = config.analizar_archivos(&archivos) else {
            return;
        };
        let aviso = format!(
            "\n\n[sentinela Pre-Done] Hallazgos pendientes en archivos tocados:\n{texto}"
        );
        if let Some(respuesta) = estado.respuesta_final.as_mut() {
            respuesta.push_str(&aviso);
            if !tx.is_closed() {
                let _ = tx.send(AgenteEvento::Token { texto: aviso }).await;
            }
        }
    }

    /* [209A-1 F1] `conversacion_id` viaja hasta el contexto de la tool para
     * el streaming de consola (`estado.sesion_llm` lo porta; el hijo
     * subagente pasa `nil` porque no tiene conversación propia). */
    pub(crate) async fn ejecutar_tool(
        &self,
        user_id: Uuid,
        turno_id: Uuid,
        conversacion_id: Uuid,
        call: &AiToolCall,
        tx: &Sender<AgenteEvento>,
    ) -> Result<crate::tool::AgentToolResult> {
        /* [Bloque 3, F4] Hook PreToolUse (bloqueable, claurst exit 2): un hook
         * que pide bloquear veta la tool ANTES de lanzarla; el modelo recibe
         * un resultado de tool denegada (nunca se ejecuta nada). Sin hooks
         * configurados es un no-op que no cambia ningún comportamiento. */
        if self
            .disparar_hook(
                EventoHook::PreToolUse,
                serde_json::json!({
                    "tool": call.nombre.clone(),
                    "tool_input": call.argumentos,
                }),
            )
            .await
        {
            self.telemetria().registrar_denegacion();
            return Ok(crate::tool::AgentToolResult {
                ok: false,
                contenido: format!(
                    "[{} BLOQUEADA POR HOOK] Un hook de política vetó esta tool antes de ejecutarla; NO la reintentes.",
                    call.nombre
                ),
                resumen: "bloqueada_por_hook".into(),
                diff: None,
                evento_extra: None,
                consola_id: None,
            });
        }
        /* [V28] PreToolUse de sentinela-core (opt-in): bloquea comandos
         * destructivos antes de ejecutarlos; el modelo recibe motivo y
         * sugerencia exacta. */
        if let Some(bloqueo) = self.bloqueo_sentinela_comando(call) {
            self.telemetria().registrar_denegacion();
            self.telemetria().registrar_sentinela_bloqueo();
            return Ok(bloqueo);
        }
        let ctx = AgentToolContext {
            user_id,
            /* [109A-2] El ámbito viaja en el ctx para que las tools de memoria
             * no puedan olvidarlo: lo fija el turno, no la tool. */
            ambito_memoria: self.turno_config.ambito_memoria,
            persistencia: self.puertos.persistencia.as_ref(),
            web_search: self.puertos.web_search.as_deref(),
            web_fetch: self.puertos.web_fetch.as_deref(),
            /* [318A-10] `ai_provider` queda reservado para tools que generen
             * texto (ninguna agnóstica lo usa hoy); el runtime usa `llm`
             * directo para el loop. El consumidor puede implementar
             * `ProviderPort` sobre su propio servicio si una tool de dominio
             * lo necesita. */
            ai_provider: None,
            sandbox_archivos: self.registry.sandbox(),
            dominio: self.puertos.dominio.as_deref(),
            todo: self.registry.todo(),
            plan: self.plan_actual(),
            navegador: self.puertos.navegador.as_deref(),
            conversacion_id,
            tx_eventos: Some(tx.clone()),
        };
        let mut resultado = self
            .registry
            .ejecutar(&call.nombre, &ctx, call.argumentos.clone())
            .await
            .map_err(|error| {
                tracing::warn!(tool = %call.nombre, args = %call.argumentos, %error, "tool del agente falló");
                error
            })?;
        /* [V28] PostToolUse de sentinela-core (opt-in): analiza el archivo
         * recién escrito/parcheado y añade los hallazgos al resultado. */
        if resultado.ok {
            self.aplicar_sentinela_post_tool(call, &mut resultado);
        }
        /* Auditoría de acción (sin secretos). */
        self.puertos
            .persistencia
            .registrar_accion(&AccionAuditable {
                turno_id,
                tool: call.nombre.clone(),
                ok: resultado.ok,
                resumen: resultado.resumen.clone(),
                argumentos_json: Some(call.argumentos.to_string()),
                /* [039A-1 04-09 H6] Se propaga el diff del cambio para que la
                 * UI lo repinte al recargar el historial. */
                diff: resultado.diff.clone(),
                /* [V97] Salida recortada para la tarjeta de tool al recargar. */
                salida: crate::tool::recortar_salida(&resultado.contenido),
            })
            .await?;
        let _ = tx;
        /* [Bloque 3, F4] Hook informativo PostToolUse con el resultado real
         * (éxito o fallo manejado; un Err del runner no llega aquí). */
        let _ = self
            .disparar_hook(
                EventoHook::PostToolUse,
                serde_json::json!({
                    "tool": call.nombre.clone(),
                    "ok": resultado.ok,
                    "resumen": resultado.resumen.clone(),
                }),
            )
            .await;
        Ok(resultado)
    }
}

#[cfg(test)]
#[path = "tools_pruebas.rs"]
mod pruebas_emisor_vivo;
