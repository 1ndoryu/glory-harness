// [V85] Núcleo compartido de `/compactar`: lo usan el servicio
// (`SesionComun::compactar_conversacion`) y la TUI (`chat --tui`), que tiene
// `HarnessCli` y no `SesionComun`. Reconstruye el historial desde la
// persistencia, pide la compactación manual al runtime y, si hubo resumen, lo
// persiste como punto de compactación de la conversación (los mensajes nunca
// se borran).

use chrono::{SecondsFormat, Utc};
use glory_harness_core::runtime::{AgentRuntime, CompactarManual};
use glory_harness_core::PersistenciaTurnos;
use uuid::Uuid;

use crate::{historial_desde_persistencia, PersistenciaSqlite};

use super::Error;

/// Compacta la conversación `conversacion_id` y persiste el punto si hubo
/// resumen. `P: ?Sized` permite pasar `&dyn AgentPersistence` desde la TUI.
pub(crate) async fn compactar_y_persistir<P: PersistenciaTurnos + ?Sized>(
    runtime: &AgentRuntime,
    persistencia: &P,
    sqlite: &PersistenciaSqlite,
    user_id: Uuid,
    conversacion_id: Uuid,
    instruccion: Option<String>,
) -> Result<CompactarManual, Error> {
    let mensajes = persistencia
        .listar_mensajes(conversacion_id)
        .await
        .map_err(|e| Error::Persistencia(e.to_string()))?;
    let historial = historial_desde_persistencia(mensajes);
    let instruccion = instruccion
        .map(|texto| texto.trim().to_owned())
        .filter(|texto| !texto.is_empty());
    let resultado = runtime
        .compactar_manual(&historial, instruccion.as_deref())
        .await;
    if let Some(resumen) = resultado.resumen.as_deref() {
        let guardado = sqlite
            .conversacion_compactar(
                user_id,
                conversacion_id,
                /* Misma precisión que `PersistenciaSqlite` usa para los
                 * mensajes: comparar nano segundos contra segundos haría
                 * perder los mensajes del mismo segundo. */
                &Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true),
                resumen,
            )
            .map_err(|e| Error::Persistencia(e.to_string()))?;
        if !guardado {
            return Err(Error::Sesion(
                "la conversación no existe o no es del usuario".into(),
            ));
        }
    }
    Ok(resultado)
}
