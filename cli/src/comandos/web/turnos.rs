//! [069A-2 F2] Turnos, cancelación y aprobaciones del modo web.
//!
//! Replica el ciclo de vida de Tauri (`desktop/src-tauri/src/main.rs`,
//! `enviar_turno`): `preparar_turno` → `ejecutar_turno` con canal mpsc →
//! reenvío a difusión SSE → `turn.finished` obligatorio. Un turno activo
//! por sesión (409 ante segundo inicio); cancelar aborta la tarea y marca
//! `cancelado` en BD; aprobar es idempotente (duplicada no ejecuta dos
//! veces). En modo `--fixture` el turno es sintético (sin proveedor).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use glory_harness_core::aprobacion::RespuestaAprobacion;
use glory_harness_core::evento::AgenteEvento;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::{Duration, MissedTickBehavior};
use uuid::Uuid;

use super::seguridad::control_inicio_turno;
use super::{autorizar_sesion, cable, error, ApiError, AppState, SesionWeb, TurnoActivo};
use crate::servicio::{reglas_permiso, ResultadoBloqueo};

/// Límite de mensaje (F6 fijará rate limits; el tamaño se valida desde F2).
const MAX_MENSAJE_CHARS: usize = 32_000;

#[derive(Debug, Deserialize)]
pub(crate) struct CrearTurno {
    pub(crate) message: String,
    pub(crate) conversacion_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ResponderAprobacion {
    pub(crate) approved: bool,
    pub(crate) siempre: Option<bool>,
    /// [V98] "Permitir esta sesión": regla Allow solo en el runtime actual.
    pub(crate) sesion: Option<bool>,
    /// [V98] Nota del usuario al rechazar: se le devuelve al modelo.
    pub(crate) nota: Option<String>,
}

/// Aborta el turno activo (si lo hay) y lo marca `cancelado` en BD para que
/// no quede como pendiente eternamente. Emite `turn.finished` salvo que se
/// indique lo contrario (el cierre de sesión ya responde al cliente).
pub(crate) async fn abortar_turno_activo(sesion: &Arc<SesionWeb>, motivo: &str) {
    let activo = sesion.turno.lock().await.take();
    if let Some(t) = activo {
        t.handle.abort();
        let comun = sesion.comun.lock().await.clone();
        let _ = comun.cancelar_turno(t.id).await;
        sesion
            .emitir(cable(
                "turn.finished",
                serde_json::json!({
                    "turn_id": t.id,
                    "ok": false,
                    "error": motivo,
                }),
            ))
            .await;
    }
}

/// `POST /api/v1/session/:id/turns` → `{ok, turn_id}`.
pub(crate) async fn iniciar_turno(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(peticion): Json<CrearTurno>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, _) = autorizar_sesion(&headers, &Method::POST, &state, &id).await?;
    // [139A-8 K12] Rate-limit global + tope de concurrencia antes de
    // cualquier trabajo del turno.
    control_inicio_turno(&state).await?;
    let mensaje = peticion.message.trim().to_string();
    if mensaje.is_empty() {
        return Err(error("peticion_invalida", "mensaje vacío"));
    }
    if mensaje.chars().count() > MAX_MENSAJE_CHARS {
        return Err(error(
            "mensaje_largo",
            "mensaje demasiado largo (máx. 32000 caracteres)",
        ));
    }

    // Conversación: la indicada (con ownership) o la actual de la sesión.
    // `SesionComun` es `Clone`: se clona bajo el lock y se usa sin retenerlo.
    let comun = sesion.comun.lock().await.clone();
    /* [V107] Comandos personalizados (`.glory/comandos/`): `/nombre args` se
     * expande a su plantilla antes de persistir y ejecutar, igual que en la
     * TUI; sin coincidencia el texto viaja tal cual. */
    let espacio = std::path::Path::new(&comun.workspace);
    let comandos = crate::comandos::web_datos::comandos_del_workspace(espacio);
    let mensaje = crate::comandos::web_datos::expandir_si_comando(&mensaje, &comandos, espacio);
    let conv_id = match peticion.conversacion_id {
        Some(c) => {
            let propias = comun
                .persistencia
                .conversaciones_listar(comun.user_id)
                .map_err(|e| error("sesion", e.to_string()))?;
            if propias.iter().any(|c0| c0.id == c) {
                c
            } else {
                return Err(error("no_encontrado", "conversación no encontrada"));
            }
        }
        /* [069A-7] Create-on-write: el front SIEMPRE crea la conversación
         * (POST /conversations) antes de enviar el primer mensaje. Si no hay
         * conversación anclada en la sesión y no se indica una, es un error
         * de contrato claro, no una auto-creación implícita. */
        None => match *sesion.conversacion_id.lock().await {
            Some(actual) => actual,
            None => {
                return Err(error(
                    "sin_conversacion",
                    "no hay conversación: crea una antes de enviar",
                ))
            }
        },
    };

    {
        let turno = sesion.turno.lock().await;
        if turno.is_some() {
            return Err(error("turno_activo", "ya hay un turno en curso"));
        }
    }

    let meta = sesion.meta.lock().await.clone();
    /* [139A-8 F6n R8] `mensaje` se MUEVE (ya no se usa después) y el clon
     * para el fixture baja a su rama (por préstamo): cero clones por turno. */
    let preparacion = comun
        .preparar_turno(conv_id, mensaje, meta)
        .await
        .map_err(|e| error("turno", e.to_string()))?;
    let turno_id = preparacion.turno_id;
    let fixture = state.fixture;

    sesion
        .emitir(cable(
            "turn.started",
            serde_json::json!({ "turn_id": turno_id }),
        ))
        .await;

    let sesion2 = Arc::clone(&sesion);
    let user_id = comun.user_id;
    let persistencia = Arc::clone(&comun.persistencia);
    let handle = tokio::spawn(async move {
        if fixture {
            turno_fixture(&sesion2, turno_id, &preparacion.mensaje_efectivo).await;
        } else {
            turno_real(&sesion2, preparacion, user_id, persistencia).await;
        }
        // Liberar el guard solo si seguimos siendo el turno activo
        // (un cancel/cierre posterior ya lo limpió y emitió su finished).
        let mut g = sesion2.turno.lock().await;
        if g.as_ref().is_some_and(|t| t.id == turno_id) {
            *g = None;
        }
    });

    sesion.turno.lock().await.replace(TurnoActivo {
        id: turno_id,
        handle,
    });

    Ok(Json(serde_json::json!({ "ok": true, "turn_id": turno_id })))
}

/// `POST /api/v1/session/:id/turns/:turn_id/cancel` — idempotente.
pub(crate) async fn cancelar_turno(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, turn_id)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, _) = autorizar_sesion(&headers, &Method::POST, &state, &id).await?;
    let tid =
        Uuid::parse_str(&turn_id).map_err(|_| error("peticion_invalida", "turn_id malformado"))?;

    let activo = sesion.turno.lock().await.as_ref().map(|t| t.id);
    match activo {
        None => Ok(Json(serde_json::json!({ "ok": true, "cancelado": false }))),
        Some(a) if a != tid => Err(error(
            "peticion_invalida",
            "el turno indicado no está activo",
        )),
        Some(_) => {
            abortar_turno_activo(&sesion, "cancelado por el usuario").await;
            Ok(Json(serde_json::json!({ "ok": true, "cancelado": true })))
        }
    }
}

/// `POST /api/v1/session/:id/approvals/:approval_id` — idempotente: una
/// aprobación tardía o duplicada responde `duplicada:true` sin ejecutar
/// la tool dos veces.
/// [129A-3] Devuelve `desperto` (el `bool` de `responder_aprobacion`): `true`
/// = el turno aguarda y ejecuta lo aprobado en este mismo turno; `false` =
/// modo entre-turnos o turno ya cerrado (el front NO debe pintar
/// "ejecutando…": hace falta un mensaje nuevo; contrato 129A-5).
pub(crate) async fn responder_aprobacion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, approval_id)): Path<(String, String)>,
    Json(peticion): Json<ResponderAprobacion>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, _) = autorizar_sesion(&headers, &Method::POST, &state, &id).await?;

    let runtime = sesion.comun.lock().await.runtime.clone();
    let pendiente = runtime
        .peticiones_aprobacion_pendientes()
        .into_iter()
        .find(|p| p.id == approval_id);
    if pendiente.is_none() {
        return Ok(Json(serde_json::json!({ "ok": true, "duplicada": true, "desperto": false })));
    }

    let nota = peticion
        .nota
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    let respuesta = if !peticion.approved {
        match nota {
            Some(texto) => RespuestaAprobacion::RechazarConNota(texto),
            None => RespuestaAprobacion::Rechazar,
        }
    } else if peticion.siempre == Some(true) {
        RespuestaAprobacion::Siempre
    } else if peticion.sesion == Some(true) {
        RespuestaAprobacion::Sesion
    } else {
        RespuestaAprobacion::Aprobar
    };
    let persistir = matches!(respuesta, RespuestaAprobacion::Siempre);
    let desperto = runtime
        .responder_aprobacion(&approval_id, respuesta)
        .map_err(|e| error("turno", e))?;
    /* [V98] "Siempre" = la regla Allow que el registro acaba de crear para la
     * clase derivada (p. ej. "comando:seguro"), persistida en config: se
     * reaplica al reconstruir el runtime y en arranques siguientes. Best-effort:
     * la respuesta ya se aplicó. */
    if persistir {
        let comun = sesion.comun.lock().await.clone();
        if let Some(regla) = runtime.registry.reglas().last().cloned() {
            if let Err(e) = reglas_permiso::guardar_regla(&comun.persistencia, regla) {
                tracing::warn!(error = %e, "regla de permiso no persistida");
            }
        }
    }
    Ok(Json(serde_json::json!({ "ok": true, "desperto": desperto })))
}

// ── Ejecución ────────────────────────────────────────────────────────────

/// [139A-8 F6n R6] Título vigente para `turn.finished`: el front lo aplica en
/// optimista y se ahorra el `listar` post-turno (el refetch que la auditoría
/// caza en `panelChatTurno`). `None` = sin fila todavía (borrador): el front
/// conserva el refetch, sin inventarse título. SELECT puntual por PK (índice
/// §R4), no un listado.
async fn titulo_actual(sesion: &Arc<SesionWeb>) -> Option<String> {
    let comun = sesion.comun.lock().await.clone();
    let conversacion_id = *sesion.conversacion_id.lock().await;
    let conversacion_id = conversacion_id?;
    comun
        .persistencia
        .conversacion_obtener(comun.user_id, conversacion_id)
        .ok()
        .flatten()
        .map(|c| c.titulo)
}

/// Turno sintético (`--fixture`): eco + `Done` sin proveedor. Comprueba el
/// ciclo de vida (started → eventos → finished) y los caminos de error.
///
/// [109A-5 F3] La secuencia de eventos es la MISMA que en el turno real
/// (`turno_real` y Tauri: `reenviar_eventos`): `Done` incluido. Ese evento es
/// el que fija el turno en curso en la UI, y sin él un turno de fixture no
/// podía reproducir el camino del badge de meta (que se ancla al pie por
/// `turno_id`), así que el fixture dejaba de servir como oráculo.
async fn turno_fixture(sesion: &Arc<SesionWeb>, turno_id: Uuid, mensaje: &str) {
    /* [V97] Fixture rico: además del eco, un mensaje Markdown (tabla, código
     * cercado y enlace) y dos tools con salida/diff para que la app ejercite
     * el render Markdown y la tarjeta de tool en el preview 8799 y en CDP.
     * [V98] C2: en modo plan (o si el mensaje menciona «plan») el fixture
     * fija una propuesta real en el runtime para recorrer GET/POST /plan. */
    let plan = preparar_plan_fixture(sesion, mensaje).await;
    let markdown = "\n\n**Resumen** del turno de fixture (V97):\n\n| Pieza | Estado |\n|---|---|\n| Markdown rico | tablas, código y enlaces |\n| Tarjeta de tool | argumentos, salida y diff |\n\n```rust\nfn saludo(nombre: &str) -> String {\n    format!(\"hola, {nombre}\")\n}\n```\n\nMás detalles en la [documentación](https://example.com/glory-harness).\n\n- Lecturas agrupadas\n- Verificación en un comando\n";
    let diff = "@@ -1,2 +1,2 @@\n-let viejo = 1;\n+let nuevo = 2;\n";
    let salida_patch = "ok: 1 archivo actualizado (+1 −1)";
    let salida_cmd = "$ cargo test -p glory-harness-core resultado\nrunning 2 tests\ntest resultado::pruebas::recorta_salida ... ok\n\ntest result: ok. 2 passed; 0 failed";
    let eventos = vec![
        AgenteEvento::Token {
            texto: format!("[fixture] eco: {mensaje}"),
        },
        AgenteEvento::Token {
            texto: markdown.to_string(),
        },
        AgenteEvento::ToolStart {
            tool: "file_patch".into(),
            argumentos: serde_json::json!({
                "ruta": "desktop/app/src/ejemplo.ts",
                "buscar": "let viejo = 1;",
                "reemplazar": "let nuevo = 2;"
            }),
        },
        AgenteEvento::ToolResult {
            tool: "file_patch".into(),
            ok: true,
            resumen: "1 archivo, +1 −1".into(),
            diff: Some(diff.to_string()),
            consola_id: None,
            salida: Some(salida_patch.to_string()),
        },
        AgenteEvento::ToolStart {
            tool: "comando".into(),
            argumentos: serde_json::json!({
                "comando": "cargo test -p glory-harness-core resultado"
            }),
        },
        AgenteEvento::ToolResult {
            tool: "comando".into(),
            ok: true,
            resumen: "comando [bajo] cargo test -p glory-harness-core resultado".into(),
            diff: None,
            consola_id: None,
            salida: Some(salida_cmd.to_string()),
        },
        AgenteEvento::Usage {
            tokens_prompt: 0,
            tokens_complecion: 0,
            ocupacion_pct: None,
            provider: None,
            modelo: None,
        },
    ];
    let mut eventos = eventos;
    if let Some((cambios, resumen)) = plan {
        eventos.push(AgenteEvento::PlanPropuesto { cambios, resumen });
    }
    eventos.push(AgenteEvento::Done { turno_id });
    for ev in eventos {
        sesion
            .emitir(cable(
                "agent.event",
                serde_json::to_value(&ev).unwrap_or(Value::Null),
            ))
            .await;
    }
    // [139A-8 F6n R6] Paridad con el turno real: el fixture también cierra con
    // título + uso para servir de oráculo del camino optimista del front.
    let titulo = titulo_actual(sesion).await;
    sesion
        .emitir(cable(
            "turn.finished",
            serde_json::json!({
                "turn_id": turno_id,
                "ok": true,
                "error": null,
                "titulo": titulo,
                "uso": { "entrada": 0, "salida": 0, "proveedor": null, "modelo": null },
            }),
        ))
        .await;
}

/// [V98] Propuesta de Plan Mode del fixture: en modo plan o cuando el mensaje
/// menciona «plan» fija en el runtime una propuesta con dos cambios (uno de
/// edición y uno de archivo nuevo) y devuelve `(cambios, resumen)` para el
/// evento `PlanPropuesto`. Fuera de plan limpia la store (igual que el
/// runtime real, que la resetea por turno).
async fn preparar_plan_fixture(
    sesion: &Arc<SesionWeb>,
    mensaje: &str,
) -> Option<(usize, String)> {
    use glory_harness_core::plan::{
        cuenta_cambios, registrar_cambio, resumen_plan, PlanPropuesto,
    };
    let comun = sesion.comun.lock().await.clone();
    let en_plan = comun.runtime.turno_config.modo == "plan"
        || mensaje.to_lowercase().contains("plan");
    if !en_plan {
        comun.runtime.fijar_plan_actual(None);
        return None;
    }
    let plan = std::sync::Arc::new(std::sync::RwLock::new(PlanPropuesto::default()));
    registrar_cambio(
        &plan,
        "desktop/app/src/ejemplo.ts",
        "export const version = 1;\n",
        "export const version = 2;\nexport const plan = true;\n",
    );
    registrar_cambio(
        &plan,
        "docs/plan-ejemplo.md",
        "",
        "# Plan de ejemplo\n\n- Revisar la propuesta\n- Aplicar los cambios\n",
    );
    let cambios = cuenta_cambios(&plan);
    let resumen = resumen_plan(&plan);
    comun.runtime.fijar_plan_actual(Some(plan));
    Some((cambios, resumen))
}

/// [109A-5 F4] Aplica la escalada de un bloqueo YA leído del plan: al tercer
/// turno consecutivo con el MISMO motivo la meta queda pausada (reloj
/// congelado, meta visible) y se publica `MetaPausadaPorBloqueo`.
///
/// Devuelve `true` solo si la pausa ocurrió AHORA: por debajo del umbral o con
/// la meta ya pausada no hay evento, porque el aviso pertenece al momento en
/// que el reloj se detiene. Sin meta activa no hay nada que pausar y tampoco
/// se toca la BD.
async fn aplicar_escalada(
    sesion: &Arc<SesionWeb>,
    conversacion_id: Uuid,
    motivo: &str,
    turnos: u32,
) -> bool {
    let mut comun = sesion.comun.lock().await.clone();
    match comun.escalar_bloqueo(conversacion_id, Some((motivo, turnos))) {
        Ok(ResultadoBloqueo::Pausada { motivo, turnos }) => {
            /* El evento viaja por el canal del turno ANTES de `turn.finished`:
             * el cliente cierra el stream con el fin del turno, así que un
             * aviso posterior se perdería. */
            sesion
                .emitir(cable(
                    "agent.event",
                    serde_json::to_value(AgenteEvento::MetaPausadaPorBloqueo { motivo, turnos })
                        .unwrap_or(Value::Null),
                ))
                .await;
            true
        }
        Ok(_) => false,
        Err(e) => {
            tracing::warn!(%conversacion_id, error = %e, "bloqueo del plan no escalado");
            false
        }
    }
}

/// [109A-5 F4] Cierra el turno escalando el bloqueo que el agente declaró en el
/// plan (motivo + turnos contados por el runtime). Sin bloqueo vigente no toca
/// la BD ni el cable: el contador vive en el plan y aquí solo se lee.
async fn escalar_bloqueo_del_turno(
    sesion: &Arc<SesionWeb>,
    runtime: &Arc<glory_harness_core::runtime::AgentRuntime>,
    conversacion_id: Uuid,
) -> bool {
    let Some(bloqueo) = runtime.bloqueo_de(conversacion_id) else {
        return false;
    };
    aplicar_escalada(sesion, conversacion_id, &bloqueo.motivo, bloqueo.turnos).await
}

/// Uso real acumulado de un turno: (tokens de prompt, tokens de completación,
/// proveedor, modelo) tal como lo reporta el runtime.
type UsoTurno = (u32, u32, Option<String>, Option<String>);

/// [139A-8 F6n R5] Ventana de coalescing del streaming (banda 50–100 ms de la
/// auditoría): los deltas de texto salen en UN cable por ventana en vez de uno
/// por token; la liveness se conserva porque la ventana es corta.
const VENTANA_COALESCING_MS: u64 = 75;
/// Techo del acumulado: un volcado gigante no espera a la ventana para salir.
const MAX_TEXTO_ACUMULADO: usize = 4_000;

/// [139A-8 F6n R5] Coalescing de deltas de streaming. El volumen del cable son
/// los fragmentos de texto (`Token`/`RazonamientoDelta`): se acumulan por
/// clase y salen como UN solo evento por ventana. El control (`ToolStart`,
/// `Usage`, `Done`…) vacía lo acumulado ANTES de viajar, así que el orden
/// relativo se conserva y el control nunca espera a la ventana. Sin esto cada
/// token era un `to_value` + un `emitir` (lock del `sse` + clon por
/// suscriptor). Puro (sin IO) para probarlo sin socket.
struct CoalescedorEventos {
    token: String,
    razonamiento: String,
}

impl CoalescedorEventos {
    fn nuevo() -> Self {
        Self {
            token: String::new(),
            razonamiento: String::new(),
        }
    }

    fn acumulado(&self) -> usize {
        self.token.len() + self.razonamiento.len()
    }

    /// Eventos listos para emitir ante la llegada de `ev`. Los deltas solo
    /// salen si llenan el techo; el control vacía primero y viaja inmediato.
    fn ingesta(&mut self, ev: AgenteEvento) -> Vec<AgenteEvento> {
        match ev {
            AgenteEvento::Token { texto } => {
                self.token.push_str(&texto);
                self.por_techo()
            }
            AgenteEvento::RazonamientoDelta { texto } => {
                self.razonamiento.push_str(&texto);
                self.por_techo()
            }
            control => {
                let mut listos = self.vaciar();
                listos.push(control);
                listos
            }
        }
    }

    /// Lo acumulado (vacío = nada que emitir; el tick de ventana es no-op).
    fn vaciar(&mut self) -> Vec<AgenteEvento> {
        let mut listos = Vec::new();
        if !self.token.is_empty() {
            listos.push(AgenteEvento::Token {
                texto: std::mem::take(&mut self.token),
            });
        }
        if !self.razonamiento.is_empty() {
            listos.push(AgenteEvento::RazonamientoDelta {
                texto: std::mem::take(&mut self.razonamiento),
            });
        }
        listos
    }

    fn por_techo(&mut self) -> Vec<AgenteEvento> {
        if self.acumulado() >= MAX_TEXTO_ACUMULADO {
            self.vaciar()
        } else {
            Vec::new()
        }
    }
}

/// Reenvía al cable SSE cada evento que el runtime publica durante el turno y
/// acumula el uso REAL mientras lo hace.
///
/// En su propia función por dos razones: el consumo termina cuando llega `Done`
/// (no cuando se cierra el canal) y el cierre del turno se lee mejor sin 30
/// líneas de contabilidad en medio.
///
/// [139A-8 F6n R5] Los deltas de texto viajan coalescados (ventana 75 ms +
/// techo 4 KB): un `to_value` + un `emitir` por lote en vez de por token. El
/// control bypassa inmediato con vaciado previo (orden conservado).
async fn reenviar_eventos(
    sesion: Arc<SesionWeb>,
    mut rx_ev: mpsc::Receiver<AgenteEvento>,
) -> UsoTurno {
    async fn emitir_lote(sesion: &Arc<SesionWeb>, lote: Vec<AgenteEvento>) {
        for ev in lote {
            sesion
                .emitir(cable(
                    "agent.event",
                    serde_json::to_value(&ev).unwrap_or(Value::Null),
                ))
                .await;
        }
    }

    let mut uso_p = 0u32;
    let mut uso_c = 0u32;
    let mut prov: Option<String> = None;
    let mut mod_: Option<String> = None;
    let mut coa = CoalescedorEventos::nuevo();
    let mut ventana = tokio::time::interval(Duration::from_millis(VENTANA_COALESCING_MS));
    ventana.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            recepcion = rx_ev.recv() => {
                let Some(ev) = recepcion else {
                    emitir_lote(&sesion, coa.vaciar()).await;
                    break;
                };
                let es_done = matches!(ev, AgenteEvento::Done { .. });
                if let AgenteEvento::Usage {
                    tokens_prompt,
                    tokens_complecion,
                    provider,
                    modelo,
                    ..
                } = &ev
                {
                    uso_p = uso_p.saturating_add(*tokens_prompt);
                    uso_c = uso_c.saturating_add(*tokens_complecion);
                    if prov.is_none() {
                        prov = provider.clone();
                    }
                    if mod_.is_none() {
                        mod_ = modelo.clone();
                    }
                }
                emitir_lote(&sesion, coa.ingesta(ev)).await;
                if es_done {
                    break;
                }
            }
            _ = ventana.tick() => {
                emitir_lote(&sesion, coa.vaciar()).await;
            }
        }
    }
    (uso_p, uso_c, prov, mod_)
}

/// Turno real: mismo patrón que Tauri (`enviar_turno`).
async fn turno_real(
    sesion: &Arc<SesionWeb>,
    preparacion: crate::servicio::PreparacionTurno,
    user_id: Uuid,
    persistencia: Arc<crate::PersistenciaSqlite>,
) {
    let turno_id = preparacion.turno_id;
    let (tx_ev, rx_ev) = mpsc::channel::<AgenteEvento>(64);
    let reenvio = tokio::spawn(reenviar_eventos(Arc::clone(sesion), rx_ev));

    let resultado = preparacion
        .runtime
        .ejecutar_turno(
            user_id,
            turno_id,
            preparacion.conversacion_id,
            preparacion.historial,
            preparacion.mensaje_efectivo,
            &tx_ev,
        )
        .await;
    drop(tx_ev);
    let (uso_p, uso_c, prov, mod_) = reenvio.await.unwrap_or((0, 0, None, None));

    match resultado {
        Ok(()) => {
            // Persistir el uso REAL (best-effort, como Tauri).
            if uso_p > 0 || uso_c > 0 || prov.is_some() {
                let _ = persistencia.turno_actualizar_uso(
                    turno_id,
                    uso_p,
                    uso_c,
                    prov.as_deref(),
                    mod_.as_deref(),
                );
            }
            /* [109A-5 F4] El turno terminó: se cierra la escalada del bloqueo
             * ANTES de anunciar el fin, para que el aviso viaje con él. */
            let _ = escalar_bloqueo_del_turno(
                sesion,
                &preparacion.runtime,
                preparacion.conversacion_id,
            )
            .await;
            /* [139A-8 F6n R6] Cierre completo: título vigente + uso acumulado.
             * El front aplica el título en optimista (sin `listar`) y toma el
             * uso como total autoritativo (la acumulación viva puede perder
             * frames ante un lector lento, ver `sse.rs`). */
            let titulo = titulo_actual(sesion).await;
            sesion
                .emitir(cable(
                    "turn.finished",
                    serde_json::json!({
                        "turn_id": turno_id,
                        "ok": true,
                        "error": null,
                        "titulo": titulo,
                        "uso": { "entrada": uso_p, "salida": uso_c, "proveedor": prov, "modelo": mod_ },
                    }),
                ))
                .await;
        }
        Err(e) => {
            sesion
                .emitir(cable(
                    "agent.event",
                    serde_json::to_value(&AgenteEvento::Error {
                        mensaje: e.to_string(),
                        retryable: true,
                    })
                    .unwrap_or(Value::Null),
                ))
                .await;
            /* Un turno fallido no se cuenta como turno bloqueado: el conteo del
             * runtime ya lo lleva el plan, pero pausar la meta por un fallo de
             * proveedor sería culpar al bloqueo de un problema de red. El
             * cierre lleva título + uso igual que el camino ok (el front solo
             * aplica el optimista cuando `ok`, pero el uso autoritativo vale
             * en ambos). */
            let titulo = titulo_actual(sesion).await;
            sesion
                .emitir(cable(
                    "turn.finished",
                    serde_json::json!({
                        "turn_id": turno_id,
                        "ok": false,
                        "error": e.to_string(),
                        "titulo": titulo,
                        "uso": { "entrada": uso_p, "salida": uso_c, "proveedor": prov, "modelo": mod_ },
                    }),
                ))
                .await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{parchear_meta, sesion_memoria, state_test};
    use super::super::COOKIE_SESION;
    use super::*;
    use axum::http::StatusCode;
    use axum::{
        body::Body,
        http::{header, Request},
    };
    use glory_harness_core::aprobacion::PeticionAprobacion;
    use tokio::time::{timeout, Duration};
    use tower::ServiceExt;

    fn post_turno(state: &Arc<AppState>, sid: &str, cookie: bool, cuerpo: &str) -> Request<Body> {
        let mut b = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1/session/{sid}/turns"))
            .header(header::CONTENT_TYPE, "application/json");
        if cookie {
            // [139A-8 K9] La cookie viaja firmada con el secreto de arranque.
            b = b.header(
                header::COOKIE,
                format!("{}={}", COOKIE_SESION, state.secreto.empaquetar(sid)),
            );
        } else {
            b = b.header(header::AUTHORIZATION, format!("Bearer {sid}"));
        }
        b.body(Body::from(cuerpo.to_string())).unwrap()
    }

    /// Espera el `turn.finished` en la difusión SSE (falla si tarda >10 s).
    async fn esperar_finished(rx: &mut tokio::sync::mpsc::Receiver<String>) -> Value {
        timeout(Duration::from_secs(10), async {
            loop {
                let en_cable = rx.recv().await.expect("canal abierto");
                let v: Value = serde_json::from_str(&en_cable).expect("cable json");
                if v["event"] == "turn.finished" {
                    return v["data"].clone();
                }
            }
        })
        .await
        .expect("turn.finished a tiempo")
    }

    /// [139A-8 F6n R5] El coalescing agrupa deltas por clase y el control
    /// vacía antes de viajar: 2 tokens + 1 control salen como lote + control
    /// (orden conservado), no como 3 cables.
    #[test]
    fn coalescing_agrupa_deltas_y_respeta_el_orden_del_control() {
        let mut coa = CoalescedorEventos::nuevo();
        assert!(coa.ingesta(AgenteEvento::Token { texto: "a".into() }).is_empty());
        assert!(coa.ingesta(AgenteEvento::Token { texto: "b".into() }).is_empty());
        let listos = coa.ingesta(AgenteEvento::ToolStart {
            tool: "leer".into(),
            argumentos: Value::Null,
        });
        assert_eq!(listos.len(), 2);
        assert!(matches!(&listos[0], AgenteEvento::Token { texto } if texto == "ab"));
        assert!(matches!(&listos[1], AgenteEvento::ToolStart { .. }));
        // Tras el vaciado no queda nada pendiente.
        assert!(coa.vaciar().is_empty());
    }

    /// [139A-8 F6n R5] Token y razonamiento no se mezclan: cada clase sale en
    /// su propio evento (el front los pinta en bloques distintos).
    #[test]
    fn coalescing_separa_token_de_razonamiento() {
        let mut coa = CoalescedorEventos::nuevo();
        assert!(coa.ingesta(AgenteEvento::Token { texto: "t".into() }).is_empty());
        assert!(coa
            .ingesta(AgenteEvento::RazonamientoDelta { texto: "r".into() })
            .is_empty());
        let listos = coa.vaciar();
        assert_eq!(listos.len(), 2);
        assert!(matches!(&listos[0], AgenteEvento::Token { .. }));
        assert!(matches!(&listos[1], AgenteEvento::RazonamientoDelta { .. }));
    }

    /// [139A-8 F6n R5] El techo evita que un volcado gigante espere a la
    /// ventana: al superarlo sale solo, sin control de por medio.
    #[test]
    fn coalescing_techo_vacia_sin_esperar_control() {
        let mut coa = CoalescedorEventos::nuevo();
        let listos = coa.ingesta(AgenteEvento::Token {
            texto: "x".repeat(MAX_TEXTO_ACUMULADO),
        });
        assert_eq!(listos.len(), 1);
        assert!(matches!(&listos[0], AgenteEvento::Token { .. }));
    }

    /// [139A-8 F6n R6] El `turn.finished` del fixture cierra con título + uso
    /// (paridad con el turno real): oráculo del camino optimista del front.
    #[tokio::test]
    async fn turno_fixture_finished_trae_titulo_y_uso() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let mut rx = sesion.sse.lock().await.suscribir().1;
        let app = super::super::router(Arc::clone(&state));

        let res = app
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);

        let fin = esperar_finished(&mut rx).await;
        assert_eq!(fin["ok"], true);
        assert!(fin.get("titulo").is_some(), "finished con título");
        assert!(fin.get("uso").is_some(), "finished con uso");
        assert!(fin["uso"].get("entrada").is_some());
        assert!(fin["uso"].get("salida").is_some());
    }

    #[tokio::test]
    async fn turno_fixture_completa_ciclo() {        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let mut rx = sesion.sse.lock().await.suscribir().1;
        let app = super::super::router(Arc::clone(&state));

        let res = app
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 4096).await.unwrap())
                .unwrap();
        assert_eq!(body["ok"], true);

        let fin = esperar_finished(&mut rx).await;
        assert_eq!(fin["ok"], true);
        assert_eq!(fin["turn_id"], body["turn_id"]);

        // El guard se liberó: un segundo turno arranca sin 409.
        let app2 = super::super::router(Arc::clone(&state));
        let res2 = app2
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"otro"}"#))
            .await
            .unwrap();
        assert_eq!(res2.status(), axum::http::StatusCode::OK);
    }

    /// [109A-5 F3] El turno de fixture reenvía `done` igual que el real: es lo
    /// que deja a la UI saber qué turno acaba de cerrarse y, con eso, anclar
    /// el badge de meta. Sin este evento el fixture no podía reproducir el
    /// camino del badge y dejaba de servir como oráculo.
    #[tokio::test]
    async fn turno_fixture_emite_done_con_el_turno() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let mut rx = sesion.sse.lock().await.suscribir().1;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);

        let mut visto_done = false;
        loop {
            let en_cable = timeout(Duration::from_secs(10), rx.recv())
                .await
                .expect("eventos del fixture a tiempo")
                .expect("canal abierto");
            let v: Value = serde_json::from_str(&en_cable).expect("cable json");
            if v["event"] == "agent.event" && v["data"]["tipo"] == "done" {
                assert!(v["data"]["turno_id"].is_string(), "done lleva turno_id");
                visto_done = true;
            }
            if v["event"] == "turn.finished" {
                break;
            }
        }
        assert!(visto_done, "el fixture debe emitir done antes de finished");
    }

    /// [V97] El fixture emite Markdown rico (tabla + código cercado) y dos
    /// tools con `salida` y `diff`: oráculo de la tarjeta de tool y del
    /// render Markdown de la app (preview 8799 y CDP).
    #[tokio::test]
    async fn turno_fixture_emite_markdown_y_tools_con_salida() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let mut rx = sesion.sse.lock().await.suscribir().1;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);

        let mut texto = String::new();
        let mut patch: Option<Value> = None;
        let mut comando: Option<Value> = None;
        loop {
            let en_cable = timeout(Duration::from_secs(10), rx.recv())
                .await
                .expect("eventos del fixture a tiempo")
                .expect("canal abierto");
            let v: Value = serde_json::from_str(&en_cable).expect("cable json");
            if v["event"] == "turn.finished" {
                break;
            }
            if v["event"] != "agent.event" {
                continue;
            }
            let d = &v["data"];
            if d["tipo"] == "token" {
                if let Some(t) = d["texto"].as_str() {
                    texto.push_str(t);
                }
            } else if d["tipo"] == "tool_result" && d["tool"] == "file_patch" {
                patch = Some(d.clone());
            } else if d["tipo"] == "tool_result" && d["tool"] == "comando" {
                comando = Some(d.clone());
            }
        }
        assert!(texto.contains("| Pieza | Estado |"), "tabla Markdown en tokens");
        assert!(texto.contains("```rust"), "bloque de código cercado");
        let patch = patch.expect("tool_result de file_patch");
        assert!(patch["diff"].as_str().is_some_and(|d| d.contains("+let nuevo = 2;")));
        assert!(patch["salida"].as_str().is_some_and(|s| s.contains("1 archivo")));
        let comando = comando.expect("tool_result de comando");
        assert!(comando["salida"].as_str().is_some_and(|s| s.contains("2 passed")));
        assert!(comando.get("diff").is_none(), "sin diff no se serializa");
    }

    #[tokio::test]
    async fn segundo_turno_devuelve_409() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        sesion.turno.lock().await.replace(TurnoActivo {
            id: Uuid::new_v4(),
            handle: tokio::spawn(std::future::pending::<()>()),
        });
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, false, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::CONFLICT);
        // Limpieza: abortar el pendiente insertado.
        let pendiente = {
            let mut g = sesion.turno.lock().await;
            g.take()
        };
        if let Some(t) = pendiente {
            t.handle.abort();
        }
    }

    #[tokio::test]
    async fn mensaje_vacio_devuelve_400() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, true, r#"{"message":"   "}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn cancelar_sin_turno_es_idempotente() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let tid = Uuid::new_v4();
        let res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/session/{sid}/turns/{tid}/cancel"))
                    // [139A-8 K9] La cookie viaja firmada.
                    .header(
                        header::COOKIE,
                        format!("{}={}", COOKIE_SESION, state.secreto.empaquetar(&sid)),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1024).await.unwrap())
                .unwrap();
        assert_eq!(body, serde_json::json!({ "ok": true, "cancelado": false }));
    }

    #[tokio::test]
    async fn aprobacion_desconocida_es_duplicada() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(state);
        let res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/session/{sid}/approvals/no-pendiente"))
                    .header(header::AUTHORIZATION, format!("Bearer {sid}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"approved":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1024).await.unwrap())
                .unwrap();
        assert_eq!(body, serde_json::json!({ "ok": true, "duplicada": true, "desperto": false }));
    }

    /// [129A-3] La aprobación web devuelve `desperto`: en entre-turnos (la
    /// sesión web no pausa el turno) es `false` aunque la petición exista —
    /// el front no debe pintar "ejecutando…" sino pedir un mensaje nuevo.
    #[tokio::test]
    async fn aprobacion_entre_turnos_devuelve_desperto_falso() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let _aguarda = sesion
            .comun
            .lock()
            .await
            .runtime
            .registry
            .registrar_peticion(PeticionAprobacion::nueva(
                "ap-1",
                "comando",
                serde_json::json!({"comando": "mkdir x"}),
                "comando:bajo:**",
            ));
        let app = super::super::router(state);
        let res = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/api/v1/session/{sid}/approvals/ap-1"))
                    .header(header::AUTHORIZATION, format!("Bearer {sid}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"approved":true}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1024).await.unwrap())
                .unwrap();
        assert_eq!(body, serde_json::json!({ "ok": true, "desperto": false }));
    }

    #[tokio::test]
    async fn sse_con_cookie_devuelve_200() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/session/{sid}/events"))
                    // [139A-8 K9] La cookie viaja firmada.
                    .header(
                        header::COOKIE,
                        format!("{}={}", COOKIE_SESION, state.secreto.empaquetar(&sid)),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::OK);
    }

    #[tokio::test]
    async fn mutacion_con_cookie_y_origen_ajeno_devuelve_403() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let mut req = post_turno(&state, &sid, true, r#"{"message":"hola"}"#);
        req.headers_mut().insert(
            header::HOST,
            header::HeaderValue::from_static("127.0.0.1:8799"),
        );
        req.headers_mut().insert(
            header::ORIGIN,
            header::HeaderValue::from_static("https://evil.example"),
        );
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::FORBIDDEN);
    }

    /// [139A-8 K9] Cookie con `sid` válido pero SIN firma → 401 (fail-closed:
    /// el formato anterior sin firmar ya no autoriza aunque la sesión exista).
    #[tokio::test]
    async fn cookie_sin_firmar_devuelve_401() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/session/{sid}/events"))
                    .header(header::COOKIE, format!("{}={sid}", COOKIE_SESION))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::UNAUTHORIZED);
    }

    /// [139A-8 K12] Ventana de inicios llena → 429 `limite_turnos`.
    #[tokio::test]
    async fn ventana_de_inicios_llena_devuelve_429() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        for _ in 0..super::super::seguridad::MAX_INICIOS_VENTANA {
            state
                .inicios_turno
                .lock()
                .await
                .push_back(std::time::Instant::now());
        }
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, false, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1024).await.unwrap())
                .unwrap();
        assert_eq!(body["code"], "limite_turnos");
    }

    /// [139A-8 K12] Tope global de turnos concurrentes → 429
    /// `demasiados_turnos` (distinto del 409 por sesión `turno_activo`).
    #[tokio::test]
    async fn tope_global_de_turnos_devuelve_429() {
        let state = state_test();
        let mut ocupadas = Vec::new();
        for _ in 0..super::super::seguridad::MAX_TURNOS_GLOBAL {
            let (_, sesion) = sesion_memoria(&state).await;
            sesion.turno.lock().await.replace(TurnoActivo {
                id: Uuid::new_v4(),
                handle: tokio::spawn(std::future::pending::<()>()),
            });
            ocupadas.push(sesion);
        }
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let res = app
            .oneshot(post_turno(&state, &sid, false, r#"{"message":"hola"}"#))
            .await
            .unwrap();
        assert_eq!(res.status(), axum::http::StatusCode::TOO_MANY_REQUESTS);
        let body: Value =
            serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 1024).await.unwrap())
                .unwrap();
        assert_eq!(body["code"], "demasiados_turnos");
        // Limpieza: abortar los pendientes insertados.
        for sesion in ocupadas {
            if let Some(t) = sesion.turno.lock().await.take() {
                t.handle.abort();
            }
        }
    }

    /// Paridad §13 a nivel socket: servidor real en puerto efímero, cliente
    /// HTTP con cookie (como `EventSource` de navegador): health → turns →
    /// SSE con campo `event:` → `turn.finished`.
    #[tokio::test]
    async fn paridad_socket_turno_fixture() {
        let state = state_test();
        let (sid, _) = sesion_memoria(&state).await;
        let app = super::super::router(Arc::clone(&state));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind efímero");
        let addr = listener.local_addr().expect("addr local");
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        let base = format!("http://{addr}");
        let cliente = reqwest::Client::new();
        // [139A-8 K9] La cookie viaja firmada con el secreto de arranque.
        let cookie = format!("{}={}", COOKIE_SESION, state.secreto.empaquetar(&sid));

        let health: Value = cliente
            .get(format!("{base}/healthz"))
            .send()
            .await
            .expect("healthz")
            .json()
            .await
            .expect("json healthz");
        assert_eq!(health["ok"], true);

        // Sin cookie ni Bearer → 401 (el navegador sin sesión no entra).
        let sin_auth = cliente
            .post(format!("{base}/api/v1/session/{sid}/turns"))
            .header("Content-Type", "application/json")
            .body(r#"{"message":"hola"}"#)
            .send()
            .await
            .expect("turns sin auth");
        assert_eq!(sin_auth.status(), reqwest::StatusCode::UNAUTHORIZED);

        // Con cookie: el turno arranca (se publica DESPUÉS de abrir el SSE,
        // porque la difusión no hace replay para suscriptores tardíos).
        let mut resp = cliente
            .get(format!("{base}/api/v1/session/{sid}/events"))
            .header("Cookie", &cookie)
            .send()
            .await
            .expect("sse");
        assert_eq!(resp.status(), reqwest::StatusCode::OK);
        let mut buf = Vec::<u8>::new();
        // Primer frame: snapshot `ready` con el campo `event:`.
        let (tipo_ready, data_ready) = timeout(Duration::from_secs(10), async {
            loop {
                let chunk = resp.chunk().await.expect("chunk sse").expect("abierto");
                buf.extend(chunk.iter().filter(|b| **b != b'\r'));
                if let Some(pos) = doble_salto(&buf) {
                    let frame = String::from_utf8_lossy(&buf[..pos]).to_string();
                    buf.drain(..pos + 2);
                    return frame_sse(&frame);
                }
            }
        })
        .await
        .expect("ready a tiempo");
        assert_eq!(tipo_ready, "ready");
        let estado: Value = serde_json::from_str(&data_ready).expect("ready json");
        assert_eq!(estado["turno_activo"], Value::Null);

        let turno: Value = cliente
            .post(format!("{base}/api/v1/session/{sid}/turns"))
            .header("Cookie", &cookie)
            .header("Content-Type", "application/json")
            .body(r#"{"message":"hola socket"}"#)
            .send()
            .await
            .expect("turns con cookie")
            .json()
            .await
            .expect("json turno");
        assert_eq!(turno["ok"], true);

        // Frames hasta `turn.finished` con su `turn_id`.
        timeout(Duration::from_secs(15), async {
            loop {
                let chunk = resp.chunk().await.expect("chunk sse").expect("abierto");
                buf.extend(chunk.iter().filter(|b| **b != b'\r'));
                while let Some(pos) = doble_salto(&buf) {
                    let frame = String::from_utf8_lossy(&buf[..pos]).to_string();
                    buf.drain(..pos + 2);
                    let (tipo, data) = frame_sse(&frame);
                    if tipo == "turn.finished" {
                        let d: Value = serde_json::from_str(&data).expect("data json");
                        assert_eq!(d["ok"], true);
                        assert_eq!(d["turn_id"], turno["turn_id"]);
                        return;
                    }
                }
            }
        })
        .await
        .expect("finished a tiempo");
        server.abort();
    }

    /* [109A-5 F4] La pausa por bloqueo es el único camino que detiene la meta
     * sin que el usuario lo pida. Aquí se prueba la reacción del backend ante
     * el bloqueo ya contado por el plan (motivo + turnos): umbral, pausa
     * durable, aviso por el cable y no repetir el aviso. Lo que NO cubre: que
     * el modelo declare el bloqueo (`REGLAS_META` lo instruye, pero declararlo
     * depende del proveedor) ni el contador del plan, que se prueba en
     * `nucleo::runtime` y en la tool `ListaTodo`. */
    #[tokio::test]
    async fn bloqueo_sostenido_tres_turnos_pausa_la_meta_y_avisa_una_sola_vez() {
        let state = state_test();
        let (sid, sesion) = sesion_memoria(&state).await;
        let (status, _) = parchear_meta(
            &state,
            &sid,
            serde_json::json!({ "meta": "cerrar el gate" }),
        )
        .await;
        assert_eq!(status, StatusCode::OK);

        let conv = sesion.conversacion_id.lock().await.expect("conversación");

        /* Dos turnos con el MISMO motivo: por debajo del umbral no hay pausa y,
         * como el reloj no se detiene, tampoco hay aviso que mandar. */
        for turnos in 1..=2 {
            let mut rx = sesion.sse.lock().await.suscribir().1;
            assert!(
                !aplicar_escalada(&sesion, conv, "falta la API key", turnos).await,
                "turno {turnos}: bajo el umbral no se pausa"
            );
            assert!(rx.try_recv().is_err(), "turno {turnos}: ni se avisa");
            let estado = sesion.comun.lock().await.meta_leer(conv).expect("estado");
            assert!(
                estado.activa.expect("meta activa").pausada_en.is_none(),
                "turno {turnos}: la meta sigue corriendo"
            );
        }

        /* Un motivo NUEVO reinicia el contador: el umbral mide el atasco, no la
         * cantidad de bloqueos distintos que hubo. */
        let mut rx = sesion.sse.lock().await.suscribir().1;
        assert!(!aplicar_escalada(&sesion, conv, "permiso denegado", 1).await);
        assert!(rx.try_recv().is_err());

        /* Tercero con el motivo original: se pausa de verdad y el aviso sale
         * con motivo y turnos para que la UI pueda explicar el porqué. */
        let mut rx = sesion.sse.lock().await.suscribir().1;
        assert!(
            aplicar_escalada(&sesion, conv, "falta la API key", 3).await,
            "al tercer turno se pausa"
        );
        let cable = rx.recv().await.expect("aviso de pausa");
        assert!(cable.contains(r#""event":"agent.event""#), "{cable}");
        assert!(
            cable.contains(r#""tipo":"meta_pausada_por_bloqueo""#),
            "{cable}"
        );
        assert!(cable.contains("falta la API key"), "{cable}");
        assert!(cable.contains(r#""turnos":3"#), "{cable}");
        let estado = sesion.comun.lock().await.meta_leer(conv).expect("estado");
        assert!(
            estado.activa.expect("meta activa").pausada_en.is_some(),
            "la meta quedó pausada, no solo avisada"
        );

        /* Un cuarto turno bloqueado ya no pausa ni avisa: el aviso pertenece al
         * instante en que el reloj se detuvo, no a cada turno atascado. */
        let mut rx = sesion.sse.lock().await.suscribir().1;
        assert!(!aplicar_escalada(&sesion, conv, "falta la API key", 4).await);
        assert!(rx.try_recv().is_err());
    }

    /* [109A-5 F4] Sin meta activa no hay reloj que congelar: el bloqueo del
     * plan no debe inventar una pausa ni tocar la BD (el comando devolvería
     * `sin_conversacion`/`sin_meta` y el turno se cerraría con ruido). */
    #[tokio::test]
    async fn escalada_sin_meta_activa_no_pausa_ni_avisa() {
        let state = state_test();
        let (_, sesion) = sesion_memoria(&state).await;
        let conv = sesion.conversacion_id.lock().await.expect("conversación");
        let mut rx = sesion.sse.lock().await.suscribir().1;
        assert!(!aplicar_escalada(&sesion, conv, "falta la API key", 9).await);
        assert!(rx.try_recv().is_err());
    }

    /// Posición del `\n\n` que cierra un frame SSE (el `\r` se filtra al
    /// acumular, así los índices son exactos).
    fn doble_salto(buf: &[u8]) -> Option<usize> {
        buf.windows(2).position(|w| w == b"\n\n")
    }
    /// `(event, data)` de un frame SSE.
    fn frame_sse(frame: &str) -> (String, String) {
        let mut tipo = "message".to_string();
        let mut datos = Vec::new();
        for linea in frame.lines() {
            if let Some(e) = linea.strip_prefix("event:") {
                tipo = e.trim().to_string();
            } else if let Some(d) = linea.strip_prefix("data:") {
                datos.push(d.trim().to_string());
            }
        }
        (tipo, datos.join("\n"))
    }
}
