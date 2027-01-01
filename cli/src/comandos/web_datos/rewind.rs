//! [V98] Rewind de conversación desde la app web/móvil (`24CA-1` C2):
//! rebobina hasta un mensaje de usuario y devuelve la conversación resultante
//! con la misma forma que `GET …/messages`. El web no tiene vault de
//! archivos: `archivos_tramo` va vacío (restaurar archivos es del escritorio
//! Tauri, que sí respalda cada escritura del agente).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use super::{
    carga_conversacion_json, conv_propia, error, sesion_y_comun, turno_en_curso, ApiError,
    AppState,
};

#[derive(Debug, Deserialize)]
pub(crate) struct PeticionRewind {
    pub(crate) hasta_mensaje_id: String,
    #[serde(default)]
    pub(crate) editar: bool,
}

/// `POST /api/v1/session/:id/conversations/:cid/rewind` — borra mensajes,
/// turnos y acciones posteriores al mensaje objetivo (con `editar` borra
/// también ese mensaje para reescribirlo).
pub(crate) async fn rebobinar(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path((id, cid)): Path<(String, String)>,
    Json(peticion): Json<PeticionRewind>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, comun) = sesion_y_comun(&headers, &Method::POST, &state, &id).await?;
    if turno_en_curso(&sesion).await {
        return Err(error("turno_activo", "hay un turno en curso"));
    }
    let conv = conv_propia(&comun, &cid).await?;
    let msg_id = Uuid::parse_str(peticion.hasta_mensaje_id.trim())
        .map_err(|_| error("peticion_invalida", "id de mensaje malformado"))?;
    comun
        .persistencia
        .rewind_conversacion(conv.id, msg_id, comun.user_id, peticion.editar)
        .map_err(|e| error("sesion", e.to_string()))?;
    let mut carga = carga_conversacion_json(&comun, &conv).await?;
    if let Some(obj) = carga.as_object_mut() {
        obj.insert("archivos_tramo".into(), Value::Array(Vec::new()));
    }
    Ok(Json(carga))
}
