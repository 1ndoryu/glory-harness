//! [V107] Comandos personalizados (`.glory/comandos/*.md`) para la app:
//! listado y expansión de `/nombre argumentos`, con la misma semántica que la
//! TUI y el chat (`core::skill::descubrir_comandos` / `expandir_comando`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::{
    extract::{Path as AxumPath, State},
    http::{HeaderMap, Method},
    Json,
};
use glory_harness_core::skill::{descubrir_comandos, expandir_comando, ComandoSlash};
use serde_json::Value;

use super::{sesion_y_comun, ApiError, AppState};

/// Directorio de comandos personalizados del workspace (paridad TUI/CLI).
pub(crate) fn dir_comandos(workspace: &Path) -> PathBuf {
    workspace.join(".glory").join("comandos")
}

/// Comandos personalizados del workspace activo, en orden alfabético.
pub(crate) fn comandos_del_workspace(workspace: &Path) -> Vec<ComandoSlash> {
    descubrir_comandos(&dir_comandos(workspace))
}

/// Expande `/nombre argumentos` si coincide un comando; si no, deja el texto
/// tal cual (los `/` fijos de la app como `/compactar` no son comandos aquí).
pub(crate) fn expandir_si_comando(
    texto: &str,
    comandos: &[ComandoSlash],
    workspace: &Path,
) -> String {
    expandir_comando(texto, comandos, Some(workspace)).unwrap_or_else(|| texto.to_string())
}

/// `GET /api/v1/session/:id/comandos` — comandos personalizados del workspace.
pub(crate) async fn listar_comandos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Value>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let comandos: Vec<Value> = comandos_del_workspace(Path::new(&comun.workspace))
        .into_iter()
        .map(|c| serde_json::json!({ "nombre": c.nombre, "descripcion": c.descripcion }))
        .collect();
    Ok(Json(serde_json::json!({ "ok": true, "comandos": comandos })))
}
