//! [V99] `GET /api/v1/session/{id}/contexto` — desglose de la ventana de
//! contexto de la conversación (panel `/context` y chip `ctx N%`). Mide el
//! historial que vería el próximo turno con el system prompt, los schemas
//! visibles y la config vigente; sin `conversacion_id` usa la conversación
//! actual de la sesión (o solo system + tools si aún es un borrador).

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, Method},
    Json,
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{error, sesion_y_comun, ApiError, AppState};

#[derive(Debug, Deserialize)]
pub(crate) struct ConsultaContexto {
    pub(crate) conversacion_id: Option<Uuid>,
}

pub(crate) async fn leer_contexto(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(consulta): Query<ConsultaContexto>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let conv = match consulta.conversacion_id {
        Some(c) => {
            let propia = comun
                .persistencia
                .conversacion_obtener(comun.user_id, c)
                .map_err(|e| error("sesion", e.to_string()))?
                .is_some();
            if !propia {
                return Err(error("no_encontrado", "conversación no encontrada"));
            }
            Some(c)
        }
        None => *sesion.conversacion_id.lock().await,
    };
    let (desglose, umbral) = comun
        .contexto_actual(conv)
        .await
        .map_err(|e| error("sesion", e.to_string()))?;
    /* f32 → JSON arrastra ruido binario (0.8 → 0.8000000119…): se redondea a
     * un decimal los porcentajes y a dos el umbral configurado. */
    let pct = f64::from(comun.runtime.turno_config.contexto.pct_compactar);
    Ok(Json(serde_json::json!({
        "ok": true,
        "max_ventana": desglose.max_ventana,
        "reserva_salida": desglose.reserva_salida,
        "system_instrucciones": desglose.system_instrucciones,
        "definiciones_tools": desglose.definiciones_tools,
        "mensajes": desglose.mensajes,
        "resultados_tools": desglose.resultados_tools,
        "total_entrada": desglose.total_entrada,
        "ocupacion_pct": (f64::from(desglose.ocupacion_pct) * 10.0).round() / 10.0,
        "umbral_pct": (f64::from(umbral) * 1000.0).round() / 10.0,
        "pct_compactar": (pct * 100.0).round() / 100.0,
    })))
}
