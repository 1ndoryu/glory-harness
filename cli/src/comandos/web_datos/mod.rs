//! [079A-1 F3] Hub de datos web: conversaciones, configuración y áreas.
//!
//! Partición de web_datos.rs (995 líneas) por dominio. Re-exporta los
//! handlers para que comandos::web siga usando web_datos::X sin cambios.
//! Helpers compartidos (sesion_y_comun, turno_en_curso, area_activa).

mod ajustes;
mod areas;
mod comandos;
mod compactar;
mod configuracion;
mod contexto;
mod conversaciones;
mod files;
mod git;
mod plan;
#[cfg(test)]
mod pruebas;
mod rewind;

pub(crate) use ajustes::{guardar_ajustes, leer_ajustes};
pub(crate) use areas::{
    archivar_conversaciones_proyecto, cambiar_workspace_ep, crear_workspace,
    eliminar_conversaciones_proyecto, eliminar_workspace, leer_workspace, listar_workspaces,
    renombrar_workspace,
};
pub(crate) use comandos::{comandos_del_workspace, expandir_si_comando, listar_comandos};
pub(crate) use compactar::compactar_web;
pub(crate) use contexto::leer_contexto;
pub(crate) use configuracion::{guardar_config, leer_config, leer_proveedores};
pub(crate) use conversaciones::{
    cargar_conversacion, conv_propia, crear_consola, crear_conversacion, eliminar_conversacion,
    escribir_consola, listar_consolas, listar_conversaciones, matar_consola,
    parchear_conversacion, salida_consola,
};
pub(crate) use files::{files_buscar, files_info, files_leer, files_listar};
pub(crate) use git::{git_accion, git_estado, git_repos};
pub(crate) use plan::{accion_plan, leer_plan};
pub(crate) use rewind::rebobinar;

use std::sync::Arc;

use axum::http::{HeaderMap, Method};

use super::web::{autorizar_sesion, error, ApiError, AppState, SesionWeb};
use crate::servicio::SesionComun;

/// Título/nombre: 1..=200 caracteres (compartido por los tres dominios).
pub(crate) const MAX_TITULO_CHARS: usize = 200;

/// [069A-Proyectos] Área de trabajo activa de la sesión. Si la ruta activa
/// (`comun.workspace`) es un directorio real pero no está registrada en la
/// tabla, se auto-registra (workspace implícito, como opencode/claurst/grok
/// usan `cwd` como área). Si no hay ruta activa, devuelve el primer workspace
/// registrado (o `None` si no hay ninguno).
fn area_activa(comun: &SesionComun) -> Result<Option<crate::Workspace>, ApiError> {
    if comun.workspace.is_empty() || comun.workspace == "<desconocido>" {
        // Sin ruta activa: primer workspace registrado, o None.
        return comun
            .persistencia
            .workspaces_listar(comun.user_id)
            .map(|ws| ws.into_iter().next())
            .map_err(|e| error("sesion", e.to_string()));
    }
    // La ruta activa de la sesión puede estar o no registrada en la tabla.
    match comun
        .persistencia
        .workspace_por_ruta(comun.user_id, &comun.workspace)
        .map_err(|e| error("sesion", e.to_string()))?
    {
        Some(ws) => Ok(Some(ws)),
        None => {
            // La ruta activa existe como directorio real pero no está
            // registrada: auto-registrarla.
            let path = std::path::Path::new(&comun.workspace);
            if path.is_dir() {
                let nombre = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Área de trabajo".to_string());
                comun
                    .persistencia
                    .workspace_crear(comun.user_id, &nombre, &comun.workspace)
                    .map(Some)
                    .map_err(|e| error("sesion", e.to_string()))
            } else {
                // La ruta persistida ya no existe (disco extraído, carpeta
                // borrada): primer workspace registrado o None.
                comun
                    .persistencia
                    .workspaces_listar(comun.user_id)
                    .map(|ws| ws.into_iter().next())
                    .map_err(|e| error("sesion", e.to_string()))
            }
        }
    }
}

/// `true` si la sesión tiene un turno en curso.
async fn turno_en_curso(sesion: &Arc<SesionWeb>) -> bool {
    sesion.turno.lock().await.is_some()
}

/// [V98] Carga JSON de una conversación con su historial: la usan
/// `GET …/messages` y el rewind para que el front se reconcilie con la misma
/// forma (`mensajes`, `acciones`, `ultimo_uso`, `usos_turno`).
pub(crate) async fn carga_conversacion_json(
    comun: &SesionComun,
    conv: &crate::InfoConversacion,
) -> Result<serde_json::Value, ApiError> {
    use glory_harness_core::PersistenciaTurnos as _;
    let mensajes = comun
        .persistencia
        .listar_mensajes(conv.id)
        .await
        .map_err(|e| error("sesion", e.to_string()))?;
    let acciones = comun
        .persistencia
        .acciones_por_conversacion(conv.id)
        .map_err(|e| error("sesion", e.to_string()))?;
    let ultimo_uso = comun
        .persistencia
        .turno_ultimo_uso_por_conversacion(conv.id)
        .map_err(|e| error("sesion", e.to_string()))?
        .map(|(provider, modelo, tokens_prompt, tokens_complecion)| {
            serde_json::json!({
                "provider": provider,
                "modelo": modelo,
                "tokens_prompt": tokens_prompt,
                "tokens_complecion": tokens_complecion,
            })
        });
    // [20-09-2026] Usos de TODOS los turnos (cada pie de turno al recargar,
    // no solo el último). Ordenados por `creado_en` desde la query.
    let usos_turno = comun
        .persistencia
        .usos_turno_por_conversacion(conv.id)
        .map_err(|e| error("sesion", e.to_string()))?
        .into_iter()
        .map(|u| {
            serde_json::json!({
                "turno_en": u.turno_en,
                "provider": u.provider,
                "modelo": u.modelo,
                "tokens_prompt": u.tokens_prompt,
                "tokens_complecion": u.tokens_complecion,
            })
        })
        .collect::<Vec<_>>();
    Ok(serde_json::json!({
        "ok": true,
        "id": conv.id,
        "titulo": conv.titulo,
        "mensajes": mensajes,
        "acciones": acciones,
        "ultimo_uso": ultimo_uso,
        "usos_turno": usos_turno,
    }))
}

async fn sesion_y_comun(
    headers: &HeaderMap,
    metodo: &Method,
    state: &AppState,
    id: &str,
) -> Result<(Arc<SesionWeb>, SesionComun), ApiError> {
    let (sesion, _) = autorizar_sesion(headers, metodo, state, id).await?;
    let comun = sesion.comun.lock().await.clone();
    Ok((sesion, comun))
}
