//! [26-12-2026] Helpers del bucle hijo extraídos de `subagente.rs` para
//! mantener el archivo bajo el tope de líneas efectivas: aviso de riesgo por
//! perfil y ensamblado del mensaje assistant con tool_call (con el
//! `reasoning_content` que exige DeepSeek en modo thinking).

use std::collections::HashSet;

use tokio::sync::mpsc::Sender;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::llm::{AiMessage, AiToolCall};
use crate::nucleo::runtime::AgentRuntime;
use crate::subagente::PerfilSubagente;

/// [059A-S3] Si el comando supera el riesgo máximo del perfil (F3: p. ej.
/// `explorar` = solo Seguro), devuelve el aviso que el hijo debe ver; en caso
/// contrario `None`. El tope del perfil manda sobre cualquier regla F1.
pub(super) fn aviso_comando_excede_perfil(perfil: &PerfilSubagente, call: &AiToolCall) -> Option<String> {
    if call.nombre != "comando" {
        return None;
    }
    let maximo = perfil.comandos_max_riesgo?;
    let nivel = crate::bash_clasificar::clasificar_comando(
        call.argumentos
            .get("comando")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(""),
    );
    if nivel > maximo {
        Some(format!(
            "[comando DENEGADA por perfil] riesgo {} supera el máximo del perfil '{}' ({}); NO la reintentes con ese comando.",
            nivel.clave(),
            perfil.id,
            maximo.clave()
        ))
    } else {
        None
    }
}

/// [059A-S3] Empuja al historial el mensaje `assistant` con la `tool_call`
/// del hijo (idem al patrón del runtime padre). Extraído para no duplicar
/// el ensamblado entre las ramas del bucle.
pub(super) fn empujar_tool_call(mensajes: &mut Vec<AiMessage>, call: &AiToolCall, razonamiento: &str) {
    mensajes.push(AiMessage {
        role: "assistant".into(),
        content: serde_json::Value::Null,
        tool_calls: Some(vec![AiToolCall {
            id: call.id.clone(),
            nombre: call.nombre.clone(),
            argumentos: call.argumentos.clone(),
        }]),
        tool_call_id: None,
        reasoning_content: if razonamiento.trim().is_empty() {
            None
        } else {
            Some(razonamiento.to_string())
        },
    });
}

/// Registra la denegación del hijo en espera: memoria local, evento SSE y
/// telemetría. Extraído para mantener baja la anidación del `select!`.
pub(super) async fn rechazar_call_hijo(
    runtime: &AgentRuntime,
    call: &AiToolCall,
    denegadas_hijo: &mut HashSet<String>,
    tx: &Sender<AgenteEvento>,
) {
    denegadas_hijo.insert(call.nombre.clone());
    let _ = tx
        .send(AgenteEvento::PermisoDenegado {
            tool: call.nombre.clone(),
            motivo: "denegada_por_usuario".into(),
        })
        .await;
    runtime.telemetria().registrar_denegacion();
}

/// Respuesta al hijo cuando no hay espera de aprobación armada: emite el
/// aviso clásico, marca la tool como denegada y devuelve el mensaje.
pub(super) async fn mensaje_sin_espera_hijo(
    call: &AiToolCall,
    denegadas_hijo: &mut HashSet<String>,
    tx: &Sender<AgenteEvento>,
) -> String {
    let _ = tx
        .send(AgenteEvento::RequiereAprobacion {
            tool: call.nombre.clone(),
            argumentos: call.argumentos.clone(),
        })
        .await;
    denegadas_hijo.insert(call.nombre.clone());
    format!(
        "[{} REQUIERE APROBACIÓN DEL USUARIO] No se ejecutó; pide confirmación y espera.",
        call.nombre
    )
}

/// Rechazo del hijo en espera: registra la denegación y devuelve el mensaje
/// que verá el modelo. Extraído para que la rama del `select!` no anide.
pub(super) async fn rechazar_y_responder(
    runtime: &AgentRuntime,
    call: &AiToolCall,
    denegadas_hijo: &mut HashSet<String>,
    tx: &Sender<AgenteEvento>,
) -> Result<Option<String>> {
    rechazar_call_hijo(runtime, call, denegadas_hijo, tx).await;
    Ok(Some(format!(
        "[{} DENEGADA] NO la reintentes; cambia de plan.",
        call.nombre
    )))
}

/// Denegación directa del hijo (sin espera): registra la tool, emite el aviso
/// y devuelve el mensaje para el modelo. Extraído para bajar anidación.
pub(super) async fn denegar_call_hijo(
    runtime: &AgentRuntime,
    call: &AiToolCall,
    denegadas_hijo: &mut HashSet<String>,
    tx: &Sender<AgenteEvento>,
) -> String {
    denegadas_hijo.insert(call.nombre.clone());
    let _ = tx
        .send(AgenteEvento::PermisoDenegado {
            tool: call.nombre.clone(),
            motivo: "denegada_por_usuario".into(),
        })
        .await;
    runtime.telemetria().registrar_denegacion();
    format!(
        "[{} DENEGADA] NO la reintentes; cambia de plan.",
        call.nombre
    )
}
