//! [25-12-2026] Procesamiento de un lote de `tool_calls` con la guarda de
//! doom-loop: misma tool+args con el mismo resultado repetida avisa al modelo
//! y, si persiste, corta el turno con motivo. El aviso/corte se resuelve por
//! turno (`resolver_lote`), no a mitad de un lote paralelo.

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use serde_json::Value;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::guardas::{
    aviso_doom_loop, aviso_doom_loop_corte, firma_tool, observar_tool, resolver_lote,
    AccionDoomLoop,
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
        let mut acciones = Vec::with_capacity(tool_calls.len());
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
            let (ok, resultado) = resultado_ultima_tool(estado);
            if ok {
                self.registrar_archivo_tocado(estado, call);
            }
            /* [V53] Edición bloqueada por política (aprobación pendiente o
             * denegada): la guarda de cierre sin edición no debe disparar. */
            if matches!(call.nombre.as_str(), "file_write" | "file_patch")
                && (resultado.contains("REQUIERE APROBACIÓN") || resultado.contains("DENEGADA"))
            {
                estado.edicion_bloqueada = true;
            }
            let firma = firma_tool(&call.nombre, &call.argumentos);
            acciones.push(observar_tool(
                &mut estado.doom_loop,
                &firma,
                &resultado,
                &guardas,
            ));
        }
        let accion = resolver_lote(&acciones);
        if let Some(paso) = aplicar_accion_doom_loop(estado, accion, tx).await {
            return Ok(paso);
        }
        Ok(PasoIteracion::ProcesarTools)
    }
}

fn resultado_ultima_tool(estado: &EstadoTurno) -> (bool, String) {
    let Some(m) = estado.mensajes.last() else {
        return (false, String::new());
    };
    /* [V53] Una tool que pide aprobación y no se ejecutó no es un éxito: si
     * contara como tal, `registrar_archivo_tocado` marcaría el archivo como
     * editado y la guarda de cierre sin edición (V44) no dispararía cuando el
     * modelo cierra pidiendo confirmación tras un `file_patch` bloqueado. */
    let ok = m.role == "tool"
        && matches!(
            &m.content,
            Value::String(s) if !s.contains("(ERROR)")
                && !s.contains("DENEGADA")
                && !s.contains("REQUIERE APROBACIÓN")
        );
    let resultado = match &m.content {
        Value::String(s) => s.clone(),
        otro => otro.to_string(),
    };
    (ok, resultado)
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

#[cfg(test)]
mod pruebas {
    use super::*;

    fn estado_con_tool(contenido: &str) -> EstadoTurno {
        let mut estado =
            EstadoTurno::nuevo("sistema".into(), vec![], "peticion".into(), Uuid::nil());
        estado.mensajes.push(AiMessage::texto("tool", contenido));
        estado
    }

    #[test]
    fn resultado_ultima_tool_no_cuenta_aprobacion_pendiente_como_exito() {
        let pendiente = estado_con_tool(
            "[file_patch REQUIERE APROBACIÓN DEL USUARIO] La acción no se ejecutó; explica al usuario qué se hará y pide confirmación.",
        );
        assert!(
            !resultado_ultima_tool(&pendiente).0,
            "sin aprobación no hubo edición (V53)"
        );
        let denegada = estado_con_tool("[file_patch DENEGADA (denegada_por_usuario)] no");
        assert!(!resultado_ultima_tool(&denegada).0);
        let ok = estado_con_tool("parche aplicado en scripts/bench/jcode_bench.py");
        assert!(resultado_ultima_tool(&ok).0);
    }
}
