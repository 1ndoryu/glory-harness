//! [V98] Plan Mode revisable desde la app (`24CA-1` C2): leer la propuesta,
//! aplicarla con checkpoint, editarla, descartarla y deshacer el último
//! checkpoint. La propuesta vive en el runtime (`plan_actual`), que la
//! resetea al empezar cada turno en modo plan.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use glory_harness_core::historial::revertir_ultimo;
use glory_harness_core::plan::{
    aplicar_plan_con_checkpoint, cambios_plan, descartar_plan, plan_aplicado, reabrir_plan,
    registrar_cambio, resumen_plan, PlanCompartida,
};
use glory_harness_core::sandbox::SandboxArchivos;
use serde::Deserialize;
use serde_json::Value;

use super::{error, sesion_y_comun, turno_en_curso, ApiError, AppState};
use crate::servicio::SesionComun;

#[derive(Debug, Deserialize)]
pub(crate) struct PeticionPlan {
    pub(crate) accion: String,
    pub(crate) ruta: Option<String>,
    pub(crate) contenido: Option<String>,
}

/// Vista JSON de la propuesta vigente (`{cambios, aplicado, resumen}`).
fn plan_json(plan: &PlanCompartida) -> Value {
    let cambios: Vec<Value> = cambios_plan(plan)
        .into_iter()
        .map(|c| {
            serde_json::json!({
                "ruta": c.ruta,
                "diff": c.diff,
                "antes": c.antes,
                "despues": c.despues,
            })
        })
        .collect();
    serde_json::json!({
        "ok": true,
        "cambios": cambios,
        "aplicado": plan_aplicado(plan),
        "resumen": resumen_plan(plan),
    })
}

/// Plan vacío (fuera de modo plan o sin propuesta).
fn plan_vacio() -> Value {
    serde_json::json!({ "ok": true, "cambios": [], "aplicado": false, "resumen": "" })
}

/// Sandbox donde aplicar el plan: el del runtime o, en `--fixture`, uno
/// temporal (el preview no debe escribir en el workspace real).
fn sandbox_de(comun: &SesionComun, fixture: bool) -> Result<Arc<SandboxArchivos>, ApiError> {
    if fixture {
        let dir = std::env::temp_dir().join("glory-harness-plan-fixture");
        std::fs::create_dir_all(&dir).map_err(|e| error("sesion", e.to_string()))?;
        return SandboxArchivos::nuevo(dir)
            .map(Arc::new)
            .map_err(|e| error("sesion", e.to_string()));
    }
    if let Some(sb) = comun.runtime.registry.sandbox() {
        return Ok(sb);
    }
    Err(error("sin_workspace", "no hay sandbox local para aplicar el plan"))
}

/// `GET /api/v1/session/:id/plan` — propuesta vigente del turno en modo plan.
pub(crate) async fn leer_plan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let (_, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    match comun.runtime.plan_actual() {
        Some(plan) => Ok(Json(plan_json(&plan))),
        None => Ok(Json(plan_vacio())),
    }
}

/// `POST /api/v1/session/:id/plan` — `{accion: aplicar|descartar|deshacer|editar}`.
/// Devuelve la vista resultante y, si hubo efecto, `resultado` legible.
pub(crate) async fn accion_plan(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(peticion): Json<PeticionPlan>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, comun) = sesion_y_comun(&headers, &Method::POST, &state, &id).await?;
    if turno_en_curso(&sesion).await {
        return Err(error("turno_activo", "hay un turno en curso"));
    }
    let Some(plan) = comun.runtime.plan_actual() else {
        return Err(error("sin_plan", "no hay propuesta de plan vigente"));
    };
    let resultado = aplicar_accion(&comun, &plan, peticion, state.fixture)?;
    let mut vista = plan_json(&plan);
    if let (Some(texto), Some(obj)) = (resultado, vista.as_object_mut()) {
        obj.insert("resultado".into(), Value::String(texto));
    }
    Ok(Json(vista))
}

/// Ejecuta la acción pedida sobre la propuesta y devuelve el resumen legible
/// (separado del handler para no anidar el `match` dentro del flujo HTTP).
fn aplicar_accion(
    comun: &SesionComun,
    plan: &PlanCompartida,
    peticion: PeticionPlan,
    fixture: bool,
) -> Result<Option<String>, ApiError> {
    match peticion.accion.as_str() {
        "aplicar" => {
            let sb = sandbox_de(comun, fixture)?;
            let resumen = aplicar_plan_con_checkpoint(plan, &sb, &comun.historial)
                .map_err(|e| error("plan", e.to_string()))?;
            Ok(Some(resumen))
        }
        "descartar" => Ok(Some(descartar_plan(plan))),
        "deshacer" => {
            let sb = sandbox_de(comun, fixture)?;
            let resumen = revertir_ultimo(&comun.historial, &sb)
                .map_err(|e| error("plan", e.to_string()))?
                .unwrap_or_else(|| "no hay checkpoints que deshacer".into());
            if plan_aplicado(plan) {
                reabrir_plan(plan);
            }
            Ok(Some(resumen))
        }
        "editar" => editar_cambio(plan, peticion.ruta, peticion.contenido),
        _ => Err(error("peticion_invalida", "acción de plan desconocida")),
    }
}

/// Sustituye el contenido propuesto de un cambio (el diff se recalcula contra
/// el estado real del archivo, igual que un `registrar_cambio` nuevo).
fn editar_cambio(
    plan: &PlanCompartida,
    ruta: Option<String>,
    contenido: Option<String>,
) -> Result<Option<String>, ApiError> {
    let ruta = ruta.unwrap_or_default();
    let contenido = contenido.unwrap_or_default();
    let antes = cambios_plan(plan)
        .into_iter()
        .find(|c| c.ruta == ruta)
        .map(|c| c.antes)
        .ok_or_else(|| error("no_encontrado", "cambio no encontrado en la propuesta"))?;
    if registrar_cambio(plan, ruta.clone(), antes, contenido).is_none() {
        return Err(error(
            "peticion_invalida",
            "el contenido editado no cambia nada",
        ));
    }
    Ok(Some(format!("Cambio editado: {ruta}")))
}
