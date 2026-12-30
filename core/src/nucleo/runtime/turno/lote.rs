//! [25-12-2026] Procesamiento de un lote de `tool_calls` con la guarda de
//! doom-loop: misma tool+args con el mismo resultado repetida avisa al modelo
//! y, si persiste, corta el turno con motivo. El aviso/corte se resuelve por
//! turno (`resolver_lote`), no a mitad de un lote paralelo.
//! [V69] Los tramos de tools de solo lectura (≥2 seguidas) corren en paralelo
//! (`paralelo.rs`); el resto del lote sigue en serie y el estado del turno se
//! actualiza siempre en el orden original.

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use serde_json::Value;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::guardas::{
    aviso_doom_loop, aviso_doom_loop_corte, firma_tool, observar_tool, resolver_lote,
    AccionDoomLoop, GuardasTurno,
};
use crate::llm::{AiMessage, AiToolCall};

use super::{EstadoTurno, PasoIteracion, PasoTool};
use crate::nucleo::runtime::AgentRuntime;

/// [V69] Qué sigue tras un paso del lote: otro índice o el corte del turno.
enum PasoDelLote {
    Seguir(usize),
    Cortar(PasoIteracion),
}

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
        let mut i = 0;
        while i < tool_calls.len() {
            let paso = self
                .procesar_paso_del_lote(
                    estado, user_id, turno_id, tool_calls, i, &guardas, &mut acciones, tx,
                )
                .await?;
            match paso {
                PasoDelLote::Seguir(siguiente) => i = siguiente,
                PasoDelLote::Cortar(corte) => return Ok(corte),
            }
        }
        let accion = resolver_lote(&acciones);
        if let Some(paso) = aplicar_accion_doom_loop(estado, accion, tx).await {
            return Ok(paso);
        }
        Ok(PasoIteracion::ProcesarTools)
    }

    /// [V69] Procesa el tramo que empieza en `i`: en paralelo si hay ≥2 tools de
    /// solo lectura seguidas (`paralelo.rs`), o una sola tool en serie.
    #[allow(clippy::too_many_arguments)]
    async fn procesar_paso_del_lote(
        &self,
        estado: &mut EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        tool_calls: &[AiToolCall],
        i: usize,
        guardas: &GuardasTurno,
        acciones: &mut Vec<AccionDoomLoop>,
        tx: &Sender<AgenteEvento>,
    ) -> Result<PasoDelLote> {
        let fin = self.fin_tramo_paralelo(estado, tool_calls, i);
        if fin - i >= 2 {
            let Some(resultados) = self
                .procesar_tramo_paralelo(estado, user_id, turno_id, &tool_calls[i..fin], tx)
                .await?
            else {
                return Ok(PasoDelLote::Cortar(PasoIteracion::ConexionCerrada));
            };
            for (offset, (ok, resultado)) in resultados.iter().enumerate() {
                let call = &tool_calls[i + offset];
                self.anotar_tool_del_lote(estado, call, *ok, resultado, guardas, acciones);
            }
            return Ok(PasoDelLote::Seguir(fin));
        }
        let call = &tool_calls[i];
        let paso_tool = self
            .procesar_una_tool(estado, user_id, turno_id, call, tx)
            .await?;
        match paso_tool {
            PasoTool::Continua => {}
            /* Cancelación real: si el SSE se cortó a mitad de la ejecución
             * de tools, no seguimos con el resto de tool_calls. */
            PasoTool::CerrarConexion => {
                return Ok(PasoDelLote::Cortar(PasoIteracion::ConexionCerrada));
            }
            /* [Bloque 3, F1] `ask_user` termina el turno: el evento
             * `Pregunta` ya se emitió y la respuesta del usuario llega como
             * su siguiente mensaje. No se persiste respuesta final (la
             * pregunta queda pendiente en el registro). */
            PasoTool::PreguntaUsuario => {
                return Ok(PasoDelLote::Cortar(PasoIteracion::TurnoCortadoPorPregunta));
            }
        }
        let (ok, resultado) = resultado_ultima_tool(estado);
        self.anotar_tool_del_lote(estado, call, ok, &resultado, guardas, acciones);
        Ok(PasoDelLote::Seguir(i + 1))
    }

    /// [V69] Anota una tool del lote ya ejecutada: archivo tocado (solo si fue
    /// bien), edición bloqueada por política y observación de doom-loop.
    fn anotar_tool_del_lote(
        &self,
        estado: &mut EstadoTurno,
        call: &AiToolCall,
        ok: bool,
        resultado: &str,
        guardas: &GuardasTurno,
        acciones: &mut Vec<AccionDoomLoop>,
    ) {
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
        acciones.push(observar_tool(&mut estado.doom_loop, &firma, resultado, guardas));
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
