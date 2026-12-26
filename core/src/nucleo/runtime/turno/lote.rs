//! [25-12-2026] Procesamiento de un lote de `tool_calls` con la guarda de
//! doom-loop: misma tool+args repetida o fallos consecutivos sin progreso
//! avisan al modelo y, si persiste, cortan el turno con motivo.

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use serde_json::Value;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::guardas::{
    aviso_doom_loop, aviso_doom_loop_corte, firma_tool, observar_tool, AccionDoomLoop,
};
use crate::llm::{AiMessage, AiToolCall};

use super::{EstadoTurno, PasoIteracion, PasoTool};
use crate::nucleo::runtime::AgentRuntime;

impl AgentRuntime {
    pub(crate) async fn procesar_lote_tools(
        &self,
        estado: &mut EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        tool_calls: &[AiToolCall],
        tx: &Sender<AgenteEvento>,
    ) -> Result<PasoIteracion> {
        let guardas = { *self.guardas.lock().unwrap_or_else(|p| p.into_inner()) };
        for call in tool_calls {
            let paso_tool = self
                .procesar_una_tool(estado, user_id, turno_id, call, tx)
                .await?;
            match paso_tool {
                PasoTool::Continua => {}
                /* Cancelación real: si el SSE se cortó a mitad de la ejecución
                 * de tools, no seguimos con el resto de tool_calls. */
                PasoTool::CerrarConexion => return Ok(PasoIteracion::ConexionCerrada),
                /* [Bloque 3, F1] `ask_user` termina el turno: el evento
                 * `Pregunta` ya se emitió y la respuesta del usuario llega como
                 * su siguiente mensaje. No se persiste respuesta final (la
                 * pregunta queda pendiente en el registro). */
                PasoTool::PreguntaUsuario => return Ok(PasoIteracion::TurnoCortadoPorPregunta),
            }
            let ok = estado.mensajes.last().is_some_and(|m| {
                m.role == "tool"
                    && matches!(
                        &m.content,
                        Value::String(s) if !s.contains("(ERROR)") && !s.contains("DENEGADA")
                    )
            });
            if ok {
                self.registrar_archivo_tocado(estado, call);
            }
            let firma = firma_tool(&call.nombre, &call.argumentos);
            let accion = observar_tool(&mut estado.doom_loop, &firma, ok, &guardas);
            if let Some(paso) = aplicar_accion_doom_loop(estado, accion, tx).await {
                return Ok(paso);
            }
        }
        Ok(PasoIteracion::ProcesarTools)
    }
}

async fn aplicar_accion_doom_loop(
    estado: &mut EstadoTurno,
    accion: AccionDoomLoop,
    tx: &Sender<AgenteEvento>,
) -> Option<PasoIteracion> {
    match accion {
        AccionDoomLoop::Continuar => None,
        AccionDoomLoop::Avisar(motivo) => {
            estado
                .mensajes
                .push(AiMessage::texto("system", aviso_doom_loop(&motivo)));
            None
        }
        AccionDoomLoop::Cortar(motivo) => {
            estado
                .mensajes
                .push(AiMessage::texto("system", aviso_doom_loop_corte(&motivo)));
            let _ = tx
                .send(AgenteEvento::Error {
                    mensaje: format!("doom-loop detectado: {motivo}"),
                    retryable: false,
                })
                .await;
            Some(PasoIteracion::DoomLoop)
        }
    }
}
