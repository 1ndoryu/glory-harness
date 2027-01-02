/* [03-09-2026] Tool `comando` + gestión de tareas de fondo (plan 318A-16,
 * F3). El núcleo define la tool y su contrato; el runner real (timeout,
 * truncado a 8 KB, background con log propio) lo aporta el consumidor vía el
 * puerto `EjecutorComando`. Fail-closed: el runtime solo registra estas tools
 * cuando el puerto está presente; sin runner, el modelo ni las ve. */

use crate::bash_clasificar::NivelRiesgo;
use crate::cadena::{clasificar_comando_cadena, pasos_comando};
use crate::error::{Error, Result};
use crate::evento::AgenteEvento;
use super::salida;
use crate::ports::{ChunkConsola, EjecutorComando, ResultadoEjecucionComando};
use crate::tool::{AgentTool, AgentToolContext, AgentToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;
use uuid::Uuid;

pub struct ToolComando {
    ejecutor: Arc<dyn EjecutorComando>,
}

impl ToolComando {
    /* [219A-5 F0] Id de la viva con el mismo comando en esta conversación,
     * si existe: el modelo a veces relanza el MISMO fondo segundos después
     * (turno 9264ab4c: doble `ping -n 25` fondo:true → 2 consolas). */
    async fn fondo_duplicado(&self, comando: &str, conversacion_id: Uuid) -> Option<String> {
        let consolas = self.ejecutor.lista().await.ok()?;
        consolas
            .iter()
            .find(|c| c.viva && c.comando == comando && c.conversacion_id == conversacion_id)
            .map(|c| c.id_ejecucion.clone())
    }
}

/* [309A-3] Lectura de argumentos de la tool `comando` (extraída de
 * `ejecutar` sin cambio de comportamiento: el archivo superaba el límite
 * de función larga en `ejecutar`). */
fn leer_argumentos(argumentos: &Value) -> Result<(String, bool)> {
    let comando = argumentos
        .get("comando")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Argumentos("comando requerido".into()))?
        .to_string();
    let fondo = argumentos
        .get("fondo")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok((comando, fondo))
}

/* [309A-3] Bomba chunks → eventos del turno (extraída de `ejecutar`).
 * Termina solo (el runner suelta su emisor al acabar) o al cerrar el turno
 * (el send falla y se corta; la UI ya no escucha y no hay nada que
 * acumular aquí). */
async fn reenviar_chunks(
    mut rx_chunk: tokio::sync::mpsc::UnboundedReceiver<ChunkConsola>,
    tx_eventos: Option<tokio::sync::mpsc::Sender<AgenteEvento>>,
    id_reenvio: String,
) {
    while let Some(chunk) = rx_chunk.recv().await {
        let Some(tx) = &tx_eventos else { break };
        let evento = AgenteEvento::ConsolaChunk {
            id_ejecucion: id_reenvio.clone(),
            flujo: chunk.flujo,
            linea: chunk.linea,
        };
        if tx.send(evento).await.is_err() {
            break;
        }
    }
}

/* [309A-3] Respuesta accionable al tope de vivas (extraída de `ejecutar`):
 * no es un fallo del comando sino del plan, con vía de escape. */
fn respuesta_tope(detalle: &str) -> AgentToolResult {
    AgentToolResult {
        ok: false,
        contenido: format!(
            "límite de consolas simultáneas: {detalle}\nConsulta comando_lista, espera a que termine alguna o mata una con comando_matar."
        ),
        resumen: "comando rechazado por tope de consolas".to_string(),
        diff: None,
        evento_extra: None,
        consola_id: None,
    }
}

/* [309A-3] Texto final del resultado (extraído de `ejecutar`). */
fn contenido_resultado(resultado: &ResultadoEjecucionComando, clave_riesgo: &str) -> String {
    match &resultado.id_fondo {
        Some(id) => format!(
            "[FONDO id={id}] riesgo {clave_riesgo}\nLanzado en background; NO lo relances, consulta con comando_status (id={id})."
        ),
        None => {
            let (texto, comprimida) =
                salida::comprimir_salida(&resultado.salida, salida::TOPE_SALIDA_AGENTE);
            let mut s = format!(
                "código de salida: {}\nriesgo clasificado: {clave_riesgo}\n{texto}",
                resultado
                    .codigo_salida
                    .map_or_else(|| "n/a".to_string(), |c| c.to_string()),
            );
            if comprimida {
                s.push_str("\n[AVISO: salida comprimida a 4 KB (cabeza + cola + errores)]");
            }
            if resultado.truncada {
                s.push_str("\n[AVISO: salida truncada a 8 KB]");
            }
            s
        }
    }
}

/* [309A-3] Evento de fin (extraído de `ejecutar`): en síncrono viaja como
 * `evento_extra` (el runtime lo emite tras `ToolResult`, en orden); en
 * fondo NO hay fin todavía (F2 lo emitirá al archivar). */
fn evento_fin(
    fondo: bool,
    id_ejecucion: &str,
    resultado: &ResultadoEjecucionComando,
    t0: std::time::Instant,
) -> Option<AgenteEvento> {
    if fondo {
        None
    } else {
        Some(AgenteEvento::ConsolaFin {
            id_ejecucion: id_ejecucion.to_string(),
            codigo: resultado.codigo_salida,
            truncada: resultado.truncada,
            duracion_ms: t0.elapsed().as_millis() as u64,
        })
    }
}

fn contenido_estado_fondo(id: &str, codigo: Option<i32>, salida: &str, truncada: bool) -> String {
    let Some(c) = codigo else {
        return format!("[FONDO id={id}] en ejecución");
    };
    let (texto, comprimida) = salida::comprimir_salida(salida, salida::TOPE_SALIDA_AGENTE);
    let mut s = format!("[FONDO id={id}] terminado con código {c}\n{texto}");
    if comprimida {
        s.push_str("\n[AVISO: salida comprimida a 4 KB (cabeza + cola + errores)]");
    }
    if truncada {
        s.push_str("\n[AVISO: salida truncada a 8 KB]");
    }
    s
}

async fn esperar_reenvio_si_sincrono(fondo: bool, reenvio: tokio::task::JoinHandle<()>) {
    if !fondo {
        let _ = reenvio.await;
    }
}

fn resultado_fondo_duplicado(dup: String, nivel: &NivelRiesgo) -> AgentToolResult {
    AgentToolResult {
        ok: true,
        contenido: format!(
            "[FONDO id={dup}] riesgo {}\nYa en curso en esta conversación (mismo comando); NO lo relances, consulta con comando_status (id={dup}).",
            nivel.clave()
        ),
        resumen: format!("comando fondo duplicado: se reutiliza {dup}"),
        diff: None,
        evento_extra: None,
        consola_id: Some(dup),
    }
}

#[async_trait]
impl AgentTool for ToolComando {
    fn id(&self) -> &'static str {
        "comando"
    }
    fn descripcion(&self) -> &'static str {
        "Ejecuta comandos simples del workspace sin shell: encadena varios con `&&` (cada paso pasa la misma jaula; sin `;`, tuberías, redirecciones ni variables) y la cadena para en el primer fallo; timeout de 120 s por paso; devuelve códigos y salida. `fondo=true` (un solo comando) → segundo plano (id). Pide juntas las verificaciones independientes."
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "comando": {"type": "string", "description": "Comando simple o cadena `a && b` de comandos simples"},
                "fondo": {"type": "boolean", "description": "true → segundo plano (devuelve id; sin `&&`)"}
            },
            "required": ["comando"]
        })
    }
    fn efecto(&self) -> bool {
        true
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let (comando, fondo) = leer_argumentos(&argumentos)?;
        let nivel = clasificar_comando_cadena(&comando);
        /* [V108] El fondo lanza un solo proceso hijo: una cadena `&&` va en
         * primer plano (el ejecutor la corre paso a paso sin shell). */
        if fondo && pasos_comando(&comando).len() > 1 {
            return Ok(AgentToolResult::error(
                "fondo=true no admite cadenas `&&`: lanza un solo comando en segundo plano o quita fondo para encadenar pasos.",
            ));
        }
        /* [219A-5 F0] Dedup de fondos idénticos: si ya hay una viva con el
         * mismo comando en esta conversación, se devuelve su id en vez de
         * engendrar un duplicado. Solo fondo: en síncrono cada ejecución
         * es intencional y barata. */
        if fondo {
            if let Some(dup) = self.fondo_duplicado(&comando, ctx.conversacion_id).await {
                return Ok(resultado_fondo_duplicado(dup, &nivel));
            }
        }
        let resumen = format!(
            "comando [{}] {}",
            nivel.clave(),
            comando.chars().take(60).collect::<String>()
        );
        /* [209A-1 F1] El id se genera ANTES de arrancar para que
         * `ConsolaInicio` preceda a cualquier chunk (el runner lo usa como
         * clave de registro en fondo y lo devuelve tal cual). Sin canal en
         * el contexto (tests) no se emite nada: el resultado final intacto. */
        let id_ejecucion = Uuid::new_v4().to_string();
        let t0 = std::time::Instant::now();
        if let Some(tx) = &ctx.tx_eventos {
            let _ = tx
                .send(AgenteEvento::ConsolaInicio {
                    id_ejecucion: id_ejecucion.clone(),
                    comando: comando.clone(),
                    conversacion_id: ctx.conversacion_id,
                })
                .await;
        }
        let (tx_chunk, rx_chunk) =
            tokio::sync::mpsc::unbounded_channel::<ChunkConsola>();
        let tx_eventos = ctx.tx_eventos.clone();
        let id_reenvio = id_ejecucion.clone();
        /* Reenvío chunks → turno (ver `reenviar_chunks`). */
        let reenvio = tokio::spawn(reenviar_chunks(rx_chunk, tx_eventos, id_reenvio));
        let resultado = match self
            .ejecutor
            .ejecutar_en_vivo(
                &id_ejecucion,
                &comando,
                ctx.conversacion_id,
                fondo,
                tx_chunk,
            )
            .await
        {
            Ok(r) => r,
            /* [209A-1 F2] Tope de vivas (ver `respuesta_tope`). */
            Err(Error::Limite(detalle)) => {
                esperar_reenvio_si_sincrono(fondo, reenvio).await;
                return Ok(respuesta_tope(&detalle));
            }
            Err(e) => return Err(e),
        };
        /* En fondo el reenvío queda detached (sigue bombeando mientras el
         * turno viva); en síncrono se reúne: el runner ya soltó su emisor y
         * solo quedan los chunks en cola, que preceden al `ToolResult`. */
        if !fondo {
            let _ = reenvio.await;
        }
        let contenido = contenido_resultado(&resultado, nivel.clave());
        /* En síncrono el fin viaja como `evento_extra` (ver `evento_fin`). */
        let evento_extra = evento_fin(fondo, &id_ejecucion, &resultado, t0);
        Ok(AgentToolResult {
            ok: true,
            contenido,
            resumen,
            diff: None,
            evento_extra,
            consola_id: Some(id_ejecucion),
        })
    }
}

pub struct ToolComandoStatus {
    ejecutor: Arc<dyn EjecutorComando>,
}

#[async_trait]
impl AgentTool for ToolComandoStatus {
    fn id(&self) -> &'static str {
        "comando_status"
    }
    fn descripcion(&self) -> &'static str {
        "Estado o salida de una tarea de fondo (`comando` fondo=true)."
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "description": "Id de la tarea de fondo"}
            },
            "required": ["id"]
        })
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let id = argumentos
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("id requerido".into()))?
            .to_string();
        let r = self.ejecutor.estado(&id).await?;
        let contenido = contenido_estado_fondo(&id, r.codigo_salida, &r.salida, r.truncada);
        Ok(AgentToolResult::ok(
            contenido,
            format!("estado de fondo {id}"),
        ))
    }
}

pub struct ToolComandoMatar {
    ejecutor: Arc<dyn EjecutorComando>,
}

#[async_trait]
impl AgentTool for ToolComandoMatar {
    fn id(&self) -> &'static str {
        "comando_matar"
    }
    fn descripcion(&self) -> &'static str {
        "Termina una tarea de fondo (`comando` fondo=true)."
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "id": {"type": "string", "description": "Id de la tarea de fondo"}
            },
            "required": ["id"]
        })
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let id = argumentos
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("id requerido".into()))?
            .to_string();
        self.ejecutor.matar(&id).await?;
        Ok(AgentToolResult::ok(
            format!("[FONDO id={id}] terminado"),
            format!("matado fondo {id}"),
        ))
    }
}

/// [209A-1 F2] `comando_lista`: vivas + recientes para el tab Consola y para
/// recuperarse del tope (`Ocupado`). Sin argumentos; filtra por conversación
/// solo en la UI (el modelo ve todas: son sus propios fondos).
pub struct ToolComandoLista {
    ejecutor: Arc<dyn EjecutorComando>,
}

#[async_trait]
impl AgentTool for ToolComandoLista {
    fn id(&self) -> &'static str {
        "comando_lista"
    }
    fn descripcion(&self) -> &'static str {
        "Lista tareas de fondo (vivas y recientes)."
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {},
            "additionalProperties": false
        })
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        _argumentos: Value,
    ) -> Result<AgentToolResult> {
        let infos = self.ejecutor.lista().await?;
        if infos.is_empty() {
            return Ok(AgentToolResult::ok(
                "sin consolas: no hay ejecuciones en segundo plano.",
                "lista de consolas vacía",
            ));
        }
        let mut lineas = Vec::with_capacity(infos.len());
        for info in &infos {
            if info.viva {
                lineas.push(format!(
                    "VIVA id={} bytes={} {}",
                    info.id_ejecucion, info.bytes, info.comando
                ));
            } else {
                lineas.push(format!(
                    "hecha id={} código={} {}",
                    info.id_ejecucion,
                    info.codigo_salida
                        .map_or_else(|| "n/a".to_string(), |c| c.to_string()),
                    info.comando
                ));
            }
        }
        Ok(AgentToolResult::ok(
            lineas.join("\n"),
            format!("lista de {} consolas", infos.len()),
        ))
    }
}

/// Registra la tool `comando` y su gestión de fondo SOLO cuando hay runner
/// (fail-closed: sin `ejecutor`, el runtime no llama a esta función y el
/// modelo no ve la tool).
pub fn registrar_tools_comando(
    registry: &mut crate::tool::AgentToolRegistry,
    ejecutor: Arc<dyn EjecutorComando>,
) {
    registry.registrar(Box::new(ToolComando {
        ejecutor: Arc::clone(&ejecutor),
    }));
    registry.registrar(Box::new(ToolComandoStatus {
        ejecutor: Arc::clone(&ejecutor),
    }));
    registry.registrar(Box::new(ToolComandoMatar {
        ejecutor: Arc::clone(&ejecutor),
    }));
    registry.registrar(Box::new(ToolComandoLista { ejecutor }));
}

#[cfg(test)]
#[path = "tests_comando.rs"]
mod tests;
