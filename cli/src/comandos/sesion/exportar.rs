//! Exportación exacta y cronológica de una conversación ([26CA-3]).
//!
//! Lee por id sin filtrar por `user_id`: sirve también para conversaciones
//! huérfanas (con `turnos`/`mensajes` pero sin fila en `conversaciones`).
//! Cada turno agrupa los mensajes cuyo `creado_en` cae en su intervalo, sus
//! acciones (`acciones`) y sus eventos (`eventos_turno`). La petición del
//! usuario sale de `mensajes` (texto íntegro) y, si no existe, del resumen
//! del turno (marcado como truncado si llegó al límite de 500 caracteres).

use std::collections::HashMap;

use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::Connection;
use uuid::Uuid;

use super::consultas::{
    leer_acciones, leer_eventos, leer_mensajes, leer_metadatos, leer_turnos, AccionFila,
    EventoFila, MensajeFila, TurnoFila,
};

/// Export completo de una conversación.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ExportConversacion {
    pub id: Uuid,
    pub metadatos: Option<MetadatosExportados>,
    pub turnos: Vec<TurnoExportado>,
    pub mensajes_sin_turno: Vec<MensajeExportado>,
}

/// Metadatos de `conversaciones` (ausentes en conversaciones huérfanas).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MetadatosExportados {
    pub user_id: Uuid,
    pub titulo: String,
    pub archivada: bool,
    pub creada_en: String,
    pub actualizada_en: String,
    pub workspace_id: Option<Uuid>,
    pub meta_texto: Option<String>,
    pub meta_iniciada_en: Option<String>,
    pub meta_pausada_en: Option<String>,
    pub meta_logros: String,
    pub compactado_en: Option<String>,
    pub resumen_compactado: Option<String>,
}

/// Un turno con su petición, respuesta, razonamiento, tools y eventos.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TurnoExportado {
    pub id: Uuid,
    pub creado_en: String,
    pub estado: String,
    pub provider: Option<String>,
    pub modelo: Option<String>,
    pub tokens_prompt: u32,
    pub tokens_complecion: u32,
    pub tools_ejecutadas: u32,
    pub duracion_ms: u64,
    pub error: Option<String>,
    pub peticion_usuario: PeticionUsuario,
    pub razonamientos: Vec<String>,
    pub respuestas: Vec<String>,
    pub mensajes: Vec<MensajeExportado>,
    pub acciones: Vec<AccionExportada>,
    pub eventos: Vec<EventoExportado>,
}

/// Petición del usuario asociada al turno.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PeticionUsuario {
    pub texto: String,
    /// `"mensajes"` (texto íntegro) o `"turno_resumen"` (respaldo de 500 chars).
    pub fuente: String,
    pub truncada: bool,
}

/// Acción (tool) de un turno.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AccionExportada {
    pub id: i64,
    pub tool: String,
    pub ok: bool,
    pub resumen: String,
    pub argumentos_json: Option<String>,
    pub diff: Option<String>,
    pub creado_en: String,
}

/// Evento del contrato guardado en `eventos_turno`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EventoExportado {
    pub id: i64,
    pub tipo: String,
    pub payload_json: String,
    pub creado_en: String,
}

/// Mensaje persistido (user/assistant/reasoning) en orden cronológico.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct MensajeExportado {
    pub id: Uuid,
    pub rol: String,
    pub contenido: String,
    pub creado_en: String,
}

/// Exporta una conversación por id, sin filtro de usuario. Devuelve una
/// exportación vacía si el id no tiene metadatos, turnos ni mensajes.
pub fn exportar_conversacion(conn: &Connection, id: Uuid) -> Result<ExportConversacion, String> {
    let metadatos = leer_metadatos(conn, id)?;
    let turnos = leer_turnos(conn, id)?;
    let mensajes = leer_mensajes(conn, id)?;
    let acciones = leer_acciones(conn, id)?;
    let eventos = leer_eventos(conn, id)?;
    Ok(construir_export(id, metadatos, turnos, mensajes, acciones, eventos))
}

fn construir_export(
    id: Uuid,
    metadatos: Option<MetadatosExportados>,
    turnos: Vec<TurnoFila>,
    mensajes: Vec<MensajeFila>,
    acciones: Vec<AccionFila>,
    eventos: Vec<EventoFila>,
) -> ExportConversacion {
    let mut acciones_por_turno: HashMap<Uuid, Vec<AccionExportada>> = HashMap::new();
    for a in acciones {
        acciones_por_turno
            .entry(a.turno_id)
            .or_default()
            .push(AccionExportada {
                id: a.id,
                tool: a.tool,
                ok: a.ok,
                resumen: a.resumen,
                argumentos_json: a.argumentos_json,
                diff: a.diff,
                creado_en: a.creado_en,
            });
    }
    let mut eventos_por_turno: HashMap<Uuid, Vec<EventoExportado>> = HashMap::new();
    for e in eventos {
        eventos_por_turno
            .entry(e.turno_id)
            .or_default()
            .push(EventoExportado {
                id: e.id,
                tipo: e.tipo,
                payload_json: e.payload_json,
                creado_en: e.creado_en,
            });
    }

    let mut mensajes_iter = mensajes.into_iter().peekable();
    let mut turnos_exportados = Vec::with_capacity(turnos.len());
    for t in turnos {
        let mut del_turno = Vec::new();
        while let Some(m) = mensajes_iter.peek() {
            if m.creado_en > t.creado_en {
                break;
            }
            if let Some(m) = mensajes_iter.next() {
                del_turno.push(m);
            }
        }
        let acciones_turno = acciones_por_turno.remove(&t.id).unwrap_or_default();
        let eventos_turno = eventos_por_turno.remove(&t.id).unwrap_or_default();
        turnos_exportados.push(construir_turno(t, del_turno, acciones_turno, eventos_turno));
    }
    let mensajes_sin_turno = mensajes_iter.map(mensaje_exportado).collect();
    ExportConversacion {
        id,
        metadatos,
        turnos: turnos_exportados,
        mensajes_sin_turno,
    }
}

fn construir_turno(
    t: TurnoFila,
    mensajes: Vec<MensajeFila>,
    acciones: Vec<AccionExportada>,
    eventos: Vec<EventoExportado>,
) -> TurnoExportado {
    let mut peticiones = Vec::new();
    let mut razonamientos = Vec::new();
    let mut respuestas = Vec::new();
    let mut mensajes_exportados = Vec::with_capacity(mensajes.len());
    for m in mensajes {
        match m.rol.as_str() {
            "user" => peticiones.push(m.contenido.clone()),
            "reasoning" => razonamientos.push(m.contenido.clone()),
            "assistant" => respuestas.push(m.contenido.clone()),
            _ => {}
        }
        mensajes_exportados.push(mensaje_exportado(m));
    }
    let peticion_usuario = if peticiones.is_empty() {
        let resumen = t.resumen.unwrap_or_default();
        PeticionUsuario {
            truncada: resumen.chars().count() >= 500,
            texto: resumen,
            fuente: "turno_resumen".into(),
        }
    } else {
        PeticionUsuario {
            texto: peticiones.join("\n\n"),
            fuente: "mensajes".into(),
            truncada: false,
        }
    };
    TurnoExportado {
        id: t.id,
        creado_en: formatear_fecha(t.creado_en),
        estado: t.estado,
        provider: t.provider,
        modelo: t.modelo,
        tokens_prompt: t.tokens_prompt,
        tokens_complecion: t.tokens_complecion,
        tools_ejecutadas: t.tools_ejecutadas,
        duracion_ms: t.duracion_ms,
        error: t.error,
        peticion_usuario,
        razonamientos,
        respuestas,
        mensajes: mensajes_exportados,
        acciones,
        eventos,
    }
}

fn mensaje_exportado(m: MensajeFila) -> MensajeExportado {
    MensajeExportado {
        id: m.id,
        rol: m.rol,
        contenido: m.contenido,
        creado_en: formatear_fecha(m.creado_en),
    }
}

fn formatear_fecha(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(SecondsFormat::Secs, true)
}
