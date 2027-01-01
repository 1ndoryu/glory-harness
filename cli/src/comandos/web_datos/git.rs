//! [089A-10] Estado Git local del workspace activo por HTTP (modo web).
//!
//! [139A-8 F5n/S8] Pasarela fina: el estado lo calcula `ServicioGit` del
//! core (única orquestación); aquí solo resolución de sesión/raíz HTTP y
//! mapeo del error a `ApiError` (se conservan los códigos que el front
//! distingue). Espejo web del comando Tauri `workspace_git_estado`: el cwd
//! se resuelve en el backend desde `comun.workspace` y la salida está acotada.
//!
//! [V100] `24CA-1` C4: multi-repo (`GET /git/repos`, descubrimiento en
//! `glory_harness_core::descubrir_repos`), estado de un repo concreto
//! (`?ruta=<prefijo>`) y acciones de staging/revertir (`POST /git/accion`).
//! Las rutas de archivo se validan en el core contra el estado de git.
//!
//! Nota: el JSON incluye `rama` (la comparte el DTO del core con desktop);
//! el front web la ignora: es aditiva, no rompe el contrato.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::{
    extract::{Path as Ruta, Query, State},
    http::{HeaderMap, Method},
    Json,
};
use serde::Deserialize;
use serde_json::Value;

use super::{area_activa, error, sesion_y_comun, ApiError, AppState};
use crate::servicio::SesionComun;
use glory_harness_core::{
    descubrir_repos, ErrorGit, EstadoGit, RepoGit, ServicioGit, PROFUNDIDAD_REPOS,
};

#[derive(Debug, Deserialize)]
pub(crate) struct ParamsGitEstado {
    /// Repo relativo al área activa (`""`/ausente = la raíz).
    pub(crate) ruta: Option<String>,
}

/// `GET /api/v1/session/{id}/git/estado[?ruta=<prefijo>]` — estado Git del
/// workspace activo o de un repo descubierto bajo él.
pub(crate) async fn git_estado(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Ruta(id): Ruta<String>,
    Query(params): Query<ParamsGitEstado>,
) -> Result<Json<EstadoGit>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let raiz = raiz_activa(&comun)?;
    let dir = resolver_repo(&raiz, params.ruta.as_deref())?;
    ServicioGit::nuevo(dir)
        .estado()
        .await
        .map(Json)
        .map_err(|fallo: ErrorGit| error(&fallo.codigo, fallo.mensaje))
}

/// `GET /api/v1/session/{id}/git/repos` — repos Git bajo el área activa
/// (hasta `PROFUNDIDAD_REPOS` carpetas). En web `ruta` es el prefijo
/// relativo al área: es lo que espera `?ruta=` de `/git/estado`.
pub(crate) async fn git_repos(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Ruta(id): Ruta<String>,
) -> Result<Json<Value>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let raiz = raiz_activa(&comun)?;
    let repos: Vec<Value> = descubrir_repos(&raiz, PROFUNDIDAD_REPOS)
        .into_iter()
        .map(|repo: RepoGit| {
            serde_json::json!({
                "nombre": repo.nombre,
                "ruta": repo.prefijo,
                "prefijo": repo.prefijo,
            })
        })
        .collect();
    Ok(Json(serde_json::json!({ "ok": true, "repos": repos })))
}

#[derive(Debug, Deserialize)]
pub(crate) struct PeticionGitAccion {
    /// `preparar` | `quitar` | `revertir`.
    pub(crate) accion: String,
    #[serde(default)]
    pub(crate) rutas: Vec<String>,
    pub(crate) ruta: Option<String>,
}

/// `POST /api/v1/session/{id}/git/accion` — preparar (`git add`), quitar del
/// índice (`git restore --staged`) o revertir archivos seguidos a HEAD.
/// Responde con el estado Git fresco del repo tocado.
pub(crate) async fn git_accion(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Ruta(id): Ruta<String>,
    Json(peticion): Json<PeticionGitAccion>,
) -> Result<Json<Value>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::POST, &state, &id).await?;
    let raiz = raiz_activa(&comun)?;
    let dir = resolver_repo(&raiz, peticion.ruta.as_deref())?;
    let servicio = ServicioGit::nuevo(dir);
    let resultado = match peticion.accion.as_str() {
        "preparar" => servicio.preparar(&peticion.rutas).await,
        "quitar" => servicio.quitar_preparado(&peticion.rutas).await,
        "revertir" => servicio.revertir(&peticion.rutas).await,
        otra => {
            return Err(error(
                "peticion_invalida",
                format!("acción Git desconocida: {otra}"),
            ))
        }
    };
    resultado.map_err(|fallo: ErrorGit| error(&fallo.codigo, fallo.mensaje))?;
    let estado = servicio
        .estado()
        .await
        .map_err(|fallo: ErrorGit| error(&fallo.codigo, fallo.mensaje))?;
    Ok(Json(serde_json::json!({ "ok": true, "estado": estado })))
}

fn raiz_activa(comun: &SesionComun) -> Result<PathBuf, ApiError> {
    let workspace = area_activa(comun)?.ok_or_else(|| {
        error(
            "workspace_no_configurado",
            "elige un workspace antes de consultar Git",
        )
    })?;
    let raiz = PathBuf::from(workspace.ruta);
    let canon = raiz
        .canonicalize()
        .map_err(|e| error("workspace_invalido", e.to_string()))?;
    if !canon.is_dir() {
        return Err(error(
            "workspace_invalido",
            "el workspace activo no es una carpeta",
        ));
    }
    Ok(canon)
}

/// Resuelve el repo pedido dentro del área activa: `None`/vacío = la raíz;
/// una ruta relativa normal que debe existir y quedar contenida.
fn resolver_repo(raiz: &Path, ruta: Option<&str>) -> Result<PathBuf, ApiError> {
    let Some(ruta) = ruta.map(str::trim).filter(|r| !r.is_empty()) else {
        return Ok(raiz.to_path_buf());
    };
    let rel = Path::new(ruta);
    let normal = !rel.is_absolute()
        && rel
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
    if !normal {
        return Err(error(
            "ruta_invalida",
            "la ruta del repositorio debe ser relativa al área activa",
        ));
    }
    let candidata = raiz
        .join(rel)
        .canonicalize()
        .map_err(|e| error("workspace_invalido", e.to_string()))?;
    if !candidata.starts_with(raiz) || !candidata.is_dir() {
        return Err(error(
            "ruta_fuera_del_area",
            "el repositorio debe estar dentro del área activa",
        ));
    }
    Ok(candidata)
}
