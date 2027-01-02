//! [079A-1 F3] Handlers web de proveedores y configuración (partido de web_datos.rs).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use glory_harness_core::hooks::ComandoGancho;
use glory_harness_core::llm::{catalogo_proveedores, LlavesProveedor};
use serde::Deserialize;
use serde_json::Value;

use super::{error, sesion_y_comun, ApiError, AppState, MAX_TITULO_CHARS};
use crate::servicio::SesionComun;
use crate::VENTANA_MINIMA;

/// Catálogo real de proveedores (los que `LlavesProveedor` conoce).
const PROVEEDORES: [&str; 6] = ["cerebras", "groq", "deepseek", "commandcode", "opencode-go", "vllm-sr"];
/// Modos de turno (`OpcionesRun::modo`).
const MODOS: [&str; 4] = ["predeterminado", "meta", "autonomo", "plan"];
/// Niveles de razonamiento (`TurnoConfig::nivel_razonamiento`); `none` lo borra.
const RAZONAMIENTOS: [&str; 4] = ["none", "low", "medium", "high"];
/// [V107] Temas de la app (`desktop/app/src/estado/tema.ts`): el backend solo
/// los valida y persiste; el front decide cómo pintarlos.
const TEMAS: [&str; 4] = ["opencode", "claro", "oscuro", "analogico"];
/// Default de `contexto_max_ventana` (igual que el servicio).
const VENTANA_DEFAULT: u32 = 150_000;

#[derive(Debug, Deserialize)]
pub(crate) struct ParcheConfig {
    pub(crate) provider: Option<String>,
    pub(crate) modelo: Option<String>,
    pub(crate) modo: Option<String>,
    pub(crate) razonamiento: Option<String>,
    pub(crate) max_ventana: Option<u32>,
    /// [V99] Umbral de auto-compactación (fracción 0.5..=0.95).
    pub(crate) pct_compactar: Option<f32>,
    /// [V107] Tema de la app (24CA-2): viaja con la sesión, no con el navegador.
    pub(crate) tema: Option<String>,
    /// `None` = campo ausente; `Some(None)` = borrar; `Some(Some(_))` = actualizar.
    pub(crate) gancho_pre_compact: Option<Option<ComandoGancho>>,
}

// ── Proveedores y configuración ──────────────────────────────────────────

/// `GET /api/v1/providers` — allowlist sin credenciales.
pub(crate) async fn leer_proveedores(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let _ = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let llaves = LlavesProveedor::from_env();
    let conteos = [
        ("cerebras", llaves.cerebras.len()),
        ("groq", llaves.groq.len()),
        ("deepseek", llaves.deepseek.len()),
        ("commandcode", llaves.commandcode.len()),
        ("opencode-go", llaves.opencode_go.len()),
        ("vllm-sr", llaves.vllm_sr.len()),
    ];
    let catalogo: std::collections::HashMap<&str, Vec<&str>> =
        catalogo_proveedores().into_iter().collect();
    let proveedores: Vec<Value> = conteos
        .into_iter()
        .map(|(nombre, claves)| {
            let modelos = catalogo.get(nombre).cloned().unwrap_or_default();
            serde_json::json!({
                "nombre": nombre,
                "disponible": claves > 0,
                "modelos": modelos,
            })
        })
        .collect();
    Ok(Json(
        serde_json::json!({ "ok": true, "proveedores": proveedores }),
    ))
}

/// `GET /api/v1/config` — solo opciones soportadas por el núcleo.
pub(crate) async fn leer_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    Ok(Json(
        serde_json::json!({ "ok": true, "config": config_efectiva(&comun)? }),
    ))
}

/// Valida el parche contra el catálogo real antes de tocar la sesión.
fn validar_parche(peticion: &ParcheConfig) -> Result<(), ApiError> {
    if let Some(p) = &peticion.provider {
        if !PROVEEDORES.contains(&p.as_str()) {
            return Err(error("peticion_invalida", "proveedor no soportado"));
        }
    }
    if let Some(m) = &peticion.modelo {
        if m.trim().is_empty() || m.chars().count() > MAX_TITULO_CHARS {
            return Err(error("peticion_invalida", "modelo inválido"));
        }
    }
    if let Some(m) = &peticion.modo {
        if !MODOS.contains(&m.as_str()) {
            return Err(error("peticion_invalida", "modo no soportado"));
        }
    }
    if let Some(r) = &peticion.razonamiento {
        if !RAZONAMIENTOS.contains(&r.as_str()) {
            return Err(error("peticion_invalida", "razonamiento no soportado"));
        }
    }
    if let Some(v) = peticion.max_ventana {
        if v < VENTANA_MINIMA {
            return Err(error("peticion_invalida", "max_ventana bajo el mínimo"));
        }
    }
    if let Some(p) = peticion.pct_compactar {
        if !(0.5..=0.95).contains(&p) {
            return Err(error("peticion_invalida", "pct_compactar fuera de rango"));
        }
    }
    if let Some(t) = &peticion.tema {
        if !TEMAS.contains(&t.as_str()) {
            return Err(error("peticion_invalida", "tema no soportado"));
        }
    }
    if let Some(Some(hook)) = &peticion.gancho_pre_compact {
        if hook.comando.trim().is_empty() {
            return Err(error("peticion_invalida", "gancho_pre_compact vacío"));
        }
        if hook.timeout_ms > 60_000 {
            return Err(error("peticion_invalida", "timeout del hook demasiado alto"));
        }
    }
    Ok(())
}

/// `PATCH /api/v1/config` — valida contra el catálogo real y reconfigura.
pub(crate) async fn guardar_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(peticion): Json<ParcheConfig>,
) -> Result<Json<Value>, ApiError> {
    validar_parche(&peticion)?;

    let (sesion, _) = sesion_y_comun(&headers, &Method::PATCH, &state, &id).await?;
    let mut comun = sesion.comun.lock().await;
    if let Some(v) = peticion.max_ventana {
        comun
            .persistencia
            .config_guardar("contexto_max_ventana", &v.to_string())
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(p) = peticion.pct_compactar {
        comun
            .persistencia
            .config_guardar(
                crate::servicio::sesion_config::CLAVE_PCT_COMPACTAR,
                &p.to_string(),
            )
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(t) = &peticion.tema {
        comun
            .persistencia
            .config_guardar("tema", t)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(hook) = &peticion.gancho_pre_compact {
        match hook {
            Some(hook) => {
                let raw = serde_json::to_string(hook)
                    .map_err(|e| error("peticion_invalida", e.to_string()))?;
                comun
                    .persistencia
                    .config_guardar("gancho_pre_compact", &raw)
                    .map_err(|e| error("sesion", e.to_string()))?;
            }
            None => comun
                .persistencia
                .config_borrar("gancho_pre_compact")
                .map_err(|e| error("sesion", e.to_string()))?,
        }
    }
    /* [FG1-069A-10 F1] Persistir cada clave en BD ANTES de reconfigurar el
     * runtime: así sobrevive a recargas (mantiene paridad con el escritorio
     * que usa configGuardar de Tauri → persistencia SQLite directa). */
    let ParcheConfig {
        provider,
        modelo,
        modo,
        razonamiento,
        max_ventana: _,
        pct_compactar: _,
        tema: _,
        gancho_pre_compact: _,
    } = &peticion;
    if let Some(p) = provider {
        comun
            .persistencia
            .config_guardar("proveedor", p)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(m) = modelo {
        comun
            .persistencia
            .config_guardar("modelo", m)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(m) = modo {
        comun
            .persistencia
            .config_guardar("modo", m)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(r) = razonamiento {
        comun
            .persistencia
            .config_guardar("nivelRazonamiento", r)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    comun
        .reconfigurar(
            peticion.provider,
            peticion.modelo,
            peticion.modo,
            peticion.razonamiento,
        )
        .map_err(|e| error("sesion", e.to_string()))?;
    let vista = config_efectiva(&comun)?;
    Ok(Json(serde_json::json!({ "ok": true, "config": vista })))
}

fn config_efectiva(comun: &SesionComun) -> Result<Value, ApiError> {
    let cfg = &comun.runtime.turno_config;
    let max_ventana = comun
        .persistencia
        .config_leer("contexto_max_ventana")
        .map_err(|e| error("sesion", e.to_string()))?
        .and_then(|t| t.trim().parse::<u32>().ok())
        .unwrap_or(VENTANA_DEFAULT);
    Ok(serde_json::json!({
        "provider": cfg.provider,
        "modelo": cfg.modelo,
        "modo": cfg.modo,
        "razonamiento": cfg.nivel_razonamiento,
        "max_ventana": max_ventana,
        /* f32 → JSON arrastra ruido binario (0.8 → 0.8000000119…). */
        "pct_compactar": (f64::from(cfg.contexto.pct_compactar) * 100.0).round() / 100.0,
        "gancho_pre_compact": comun
            .persistencia
            .config_leer("gancho_pre_compact")
            .map_err(|e| error("sesion", e.to_string()))?
            .and_then(|raw| serde_json::from_str::<ComandoGancho>(&raw).ok()),
        /* [V107] Tema guardado por la app; `null` si aún no eligió uno. */
        "tema": comun
            .persistencia
            .config_leer("tema")
            .map_err(|e| error("sesion", e.to_string()))?,
        "workspace": comun.workspace,
    }))
}
