//! [24CA-1 F2b] Compactación por demanda en modo web (`POST /compactar`).
//!
//! Espejo HTTP del comando Tauri `compactar_conversacion`: falla con turno en
//! curso y devuelve las métricas sin el resumen (que se persiste como punto
//! de compactación). La conversación debe existir y ser del usuario.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{error, sesion_y_comun, turno_en_curso, ApiError, AppState, MAX_TITULO_CHARS};

#[derive(Debug, Deserialize)]
pub(crate) struct PeticionCompactar {
    pub(crate) conversacion_id: String,
    pub(crate) instruccion: Option<String>,
}

/// `POST /api/v1/session/{id}/compactar` con `{conversacion_id, instruccion?}`.
pub(crate) async fn compactar_web(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(peticion): Json<PeticionCompactar>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, comun) = sesion_y_comun(&headers, &Method::POST, &state, &id).await?;
    if turno_en_curso(&sesion).await {
        return Err(error("turno_activo", "hay un turno en curso"));
    }
    if peticion
        .instruccion
        .as_deref()
        .map(|texto| texto.chars().count() > MAX_TITULO_CHARS)
        .unwrap_or(false)
    {
        return Err(error("peticion_invalida", "instrucción demasiado larga"));
    }
    let conv = Uuid::parse_str(peticion.conversacion_id.trim())
        .map_err(|_| error("peticion_invalida", "id de conversación malformado"))?;
    let propia = comun
        .persistencia
        .conversaciones_listar(comun.user_id)
        .map_err(|e| error("sesion", e.to_string()))?
        .into_iter()
        .any(|c| c.id == conv);
    if !propia {
        return Err(error("no_encontrado", "conversación no encontrada"));
    }
    let r = comun
        .compactar_conversacion(conv, peticion.instruccion)
        .await
        .map_err(|e| error("sesion", e.to_string()))?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "compactado": r.compactado,
        "motivo": r.motivo,
        "tokens_antes": r.tokens_antes,
        "tokens_despues": r.tokens_despues,
        "ahorro_pct": r.ahorro_pct,
        "ocupacion_pct": r.ocupacion_pct,
        "tramos": r.tramos,
    })))
}
