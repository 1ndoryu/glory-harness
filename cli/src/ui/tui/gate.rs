//! [059A-S3/B3] Gate de aprobación (tres vías) de la TUI entre turnos:
//! Rechazar / Permitir una vez / Permitir siempre. Extraído de `bucle.rs`
//! (el worker está al límite de tamaño del gate). Misma semántica que
//! el REPL (`chat.rs::resolver_aprobaciones`): "Permitir siempre" pide
//! confirmación antes de persistir la regla de la CLASE (categoría + `**`);
//! el texto libre se convierte en el siguiente mensaje del usuario.
//!
//! [V68] Cada petición se presenta con una tarjeta interactiva
//! (`EventoTui::Aprobacion`): la UI responde `y` (una vez), `a` (sesión,
//! directo), `n` (rechazar) o `Esc` (`CANCELAR_APROBACION`: la petición
//! sigue pendiente y no se reenvía el turno). Lo tecleado a mano conserva
//! las palabras clave anteriores y `s` sigue pidiendo confirmación `[s/n]`.

use super::{AgentRuntime, EventoTui};
use glory_harness_core::aprobacion::{PeticionAprobacion, RespuestaAprobacion};

/// [V68] Señal interna de la UI al pulsar `Esc` en la tarjeta de aprobación:
/// el gate deja de esperar sin resolver la petición (sigue pendiente) y no
/// reenvía el mensaje original.
pub(crate) const CANCELAR_APROBACION: &str = "/cancelar-aprobacion";

/// Resultado de atender una petición en el gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultadoPeticion {
    /// Respondida con palabra clave o tarjeta (seguir con la siguiente).
    Resuelta,
    /// No se pudo aplicar (p. ej. `s` sin confirmar): el turno no se reenvía.
    NoAplicada,
    /// Cancelada con `Esc` o con texto libre: cortar el gate sin reenviar.
    Cortar,
}

/// Aplica una decisión de aprobación y publica el aviso del resultado.
fn aplicar_decision(
    runtime: &AgentRuntime,
    peticion: &PeticionAprobacion,
    respuesta: RespuestaAprobacion,
    aviso: String,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) -> bool {
    runtime
        .responder_aprobacion(&peticion.id, respuesta)
        .map(|_| {
            let _ = tx_eventos.send(EventoTui::Estado(aviso));
        })
        .is_ok()
}

/// Aviso de "permitida siempre" (misma redacción que el REPL).
fn aviso_siempre(peticion: &PeticionAprobacion) -> String {
    format!(
        "✓ permitida siempre: la clase '{}' ya no preguntará",
        peticion.clasificacion
    )
}

/// Confirmación de `s` tecleado: pide `[s/n]` antes de persistir la regla de
/// la clase. `None` = canal cerrado (el llamador envía `Fin`); `Some(true)`
/// = confirmado.
async fn confirmar_siempre(
    peticion: &PeticionAprobacion,
    rx_entrada: &mut tokio::sync::mpsc::Receiver<String>,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) -> Option<bool> {
    let _ = tx_eventos.send(EventoTui::Estado(format!(
        "¿Permitir SIEMPRE la clase '{}'? [s/n]",
        peticion.clasificacion
    )));
    let conf = rx_entrada.recv().await?;
    Some(matches!(
        conf.trim().to_lowercase().as_str(),
        "s" | "si" | "siempre" | "y" | "yes" | "confirmar"
    ))
}

/// `s` tecleado: confirma `[s/n]` y aplica «siempre» si se confirma.
/// `None` = canal cerrado; `Some(false)` = no confirmado (sigue pendiente).
async fn resolver_siempre(
    runtime: &AgentRuntime,
    peticion: &PeticionAprobacion,
    rx_entrada: &mut tokio::sync::mpsc::Receiver<String>,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) -> Option<bool> {
    match confirmar_siempre(peticion, rx_entrada, tx_eventos).await {
        None => None,
        Some(true) => Some(aplicar_decision(
            runtime,
            peticion,
            RespuestaAprobacion::Siempre,
            aviso_siempre(peticion),
            tx_eventos,
        )),
        Some(false) => {
            let _ = tx_eventos.send(EventoTui::Estado(
                "(cancelado — la petición sigue pendiente)".into(),
            ));
            Some(false)
        }
    }
}

/// Atiende una petición: publica la tarjeta y traduce la línea de entrada a
/// una respuesta. `None` = canal cerrado (el llamador envía `Fin`).
async fn atender_peticion(
    runtime: &AgentRuntime,
    peticion: &PeticionAprobacion,
    rx_entrada: &mut tokio::sync::mpsc::Receiver<String>,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    reintento: &mut Option<String>,
) -> Option<ResultadoPeticion> {
    let _ = tx_eventos.send(EventoTui::Aprobacion(peticion.clone()));
    let linea = rx_entrada.recv().await?;
    let decision = linea.trim().to_lowercase();
    let aplicada = match decision.as_str() {
        "n" | "no" | "rechazar" | "denegar" => aplicar_decision(
            runtime,
            peticion,
            RespuestaAprobacion::Rechazar,
            format!(
                "✗ clase '{}' denegada en esta conversación",
                peticion.clasificacion
            ),
            tx_eventos,
        ),
        "y" | "p" | "permitir" | "si" | "aprobar" | "ok" => aplicar_decision(
            runtime,
            peticion,
            RespuestaAprobacion::Aprobar,
            "✓ permitida (solo esta vez)".into(),
            tx_eventos,
        ),
        /* La tecla `a` de la tarjeta manda `siempre`: ya es la confirmación
         * explícita (sesión), sin segundo paso. */
        "a" | "siempre" | "always" | "allow" => aplicar_decision(
            runtime,
            peticion,
            RespuestaAprobacion::Siempre,
            aviso_siempre(peticion),
            tx_eventos,
        ),
        /* `s` tecleado: conserva la confirmación previa `[s/n]`. */
        "s" => resolver_siempre(runtime, peticion, rx_entrada, tx_eventos).await?,
        CANCELAR_APROBACION => {
            let _ = tx_eventos.send(EventoTui::Estado(
                "(aprobación cancelada — la petición sigue pendiente)".into(),
            ));
            return Some(ResultadoPeticion::Cortar);
        }
        _ => {
            /* Texto libre: respuesta del usuario al agente. Se convierte en
             * el siguiente mensaje sin resolver la petición estructurada. */
            *reintento = Some(linea);
            return Some(ResultadoPeticion::Cortar);
        }
    };
    Some(if aplicada {
        ResultadoPeticion::Resuelta
    } else {
        ResultadoPeticion::NoAplicada
    })
}

/// [059A-S3] Gate de aprobación (tres vías) entre turnos, extraído de
/// `spawn_worker`: si el turno dejó peticiones `ask` pendientes, publica una
/// tarjeta por cada una y lee la decisión del canal de entrada (la UI queda
/// viva; el prompt lo indica). Devuelve `Some(todo_resuelto)` salvo que el
/// canal de entrada se cierre (`None` = Fin ya enviado, terminar worker).
pub(crate) async fn resolver_gate_aprobaciones(
    runtime: &AgentRuntime,
    rx_entrada: &mut tokio::sync::mpsc::Receiver<String>,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    reintento: &mut Option<String>,
) -> Option<bool> {
    /* Nace en false: solo hay reenvío si hubo peticiones y todas se
     * resolvieron con palabra clave. Con true inicial, sin pendientes el
     * worker reenviaba el último mensaje en bucle sin esperar entrada. */
    let mut todo_resuelto = false;
    'gate: loop {
        let pendientes = runtime.peticiones_aprobacion_pendientes();
        if pendientes.is_empty() {
            break 'gate;
        }
        todo_resuelto = true;
        for peticion in &pendientes {
            let Some(resultado) =
                atender_peticion(runtime, peticion, rx_entrada, tx_eventos, reintento).await
            else {
                let _ = tx_eventos.send(EventoTui::Fin);
                return None;
            };
            if resultado == ResultadoPeticion::Cortar {
                todo_resuelto = false;
                break 'gate;
            }
            if resultado == ResultadoPeticion::NoAplicada {
                todo_resuelto = false;
            }
        }
    }

    Some(todo_resuelto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistencia::PersistenciaMemoria;
    use glory_harness_core::llm::{LlavesProveedor, LlmProviderService};
    use glory_harness_core::runtime::{AgentRuntime, PuertosHarness, TurnoConfig};
    use glory_harness_core::tool::AgentToolRegistry;
    use std::sync::Arc;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn sin_pendientes_no_pide_reintento() {
        let persistencia = Arc::new(PersistenciaMemoria::nuevo());
        let llm = Arc::new(LlmProviderService::new(LlavesProveedor::from_env()));
        let puertos = PuertosHarness {
            persistencia,
            llm,
            web_search: None,
            web_fetch: None,
            dominio: None,
            ejecutor_comando: None,
            programador_tareas: None,
            navegador: None,
        };
        let runtime = AgentRuntime::nuevo(AgentToolRegistry::new(), puertos, TurnoConfig::default());
        let (_tx_entrada, mut rx_entrada) = mpsc::channel::<String>(1);
        let (tx_eventos, _rx_eventos) = mpsc::unbounded_channel::<EventoTui>();
        let mut reintento = None;
        let resultado =
            resolver_gate_aprobaciones(&runtime, &mut rx_entrada, &tx_eventos, &mut reintento).await;
        assert_eq!(resultado, Some(false));
        assert!(reintento.is_none());
    }
}
