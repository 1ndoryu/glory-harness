//! Consultas SQLite de la exportación de conversaciones ([26CA-3]).

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use super::exportar::MetadatosExportados;

pub(super) struct TurnoFila {
    pub(super) id: Uuid,
    pub(super) creado_en: DateTime<Utc>,
    pub(super) estado: String,
    pub(super) provider: Option<String>,
    pub(super) modelo: Option<String>,
    pub(super) tokens_prompt: u32,
    pub(super) tokens_complecion: u32,
    pub(super) tools_ejecutadas: u32,
    pub(super) duracion_ms: u64,
    pub(super) error: Option<String>,
    pub(super) resumen: Option<String>,
}

pub(super) struct MensajeFila {
    pub(super) id: Uuid,
    pub(super) rol: String,
    pub(super) contenido: String,
    pub(super) creado_en: DateTime<Utc>,
}

pub(super) struct AccionFila {
    pub(super) turno_id: Uuid,
    pub(super) id: i64,
    pub(super) tool: String,
    pub(super) ok: bool,
    pub(super) resumen: String,
    pub(super) argumentos_json: Option<String>,
    pub(super) diff: Option<String>,
    pub(super) creado_en: String,
}

pub(super) struct EventoFila {
    pub(super) turno_id: Uuid,
    pub(super) id: i64,
    pub(super) tipo: String,
    pub(super) payload_json: String,
    pub(super) creado_en: String,
}

/// Fila de `session list --todas`: conversación de cualquier usuario o
/// huérfana (con `mensajes`/`turnos` pero sin fila en `conversaciones`).
pub(super) struct ConversacionListada {
    pub(super) id: String,
    pub(super) user_id: Option<String>,
    pub(super) titulo: String,
    pub(super) archivada: bool,
    pub(super) actualizada_en: String,
    pub(super) mensajes: u32,
    pub(super) turnos: u32,
}

/// Todas las conversaciones de la BD (cualquier usuario) más las huérfanas
/// (ids con `mensajes`/`turnos` sin fila en `conversaciones`), recientes
/// primero. No filtra por usuario ni parsea ids: una fila corrupta se lista
/// tal cual en vez de tumbar el listado.
pub(super) fn listar_todas(conn: &Connection) -> Result<Vec<ConversacionListada>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT c.id, c.user_id, c.titulo, c.archivada, c.actualizada_en,
                    (SELECT COUNT(*) FROM mensajes m WHERE m.conversacion_id = c.id),
                    (SELECT COUNT(*) FROM turnos t WHERE t.conversacion_id = c.id)
               FROM conversaciones c
             UNION ALL
             SELECT h.id, NULL, '', 0, h.ultima,
                    (SELECT COUNT(*) FROM mensajes m WHERE m.conversacion_id = h.id),
                    (SELECT COUNT(*) FROM turnos t WHERE t.conversacion_id = h.id)
               FROM (
                 SELECT conversacion_id AS id, MAX(creado_en) AS ultima FROM (
                   SELECT conversacion_id, creado_en FROM mensajes
                   UNION ALL
                   SELECT conversacion_id, creado_en FROM turnos
                 ) GROUP BY conversacion_id
               ) h
              WHERE h.id NOT IN (SELECT id FROM conversaciones)
             ORDER BY 5 DESC, 1 ASC",
        )
        .map_err(|e| e.to_string())?;
    let filas = stmt
        .query_map([], |f| {
            Ok((
                f.get::<_, String>(0)?,
                f.get::<_, Option<String>>(1)?,
                f.get::<_, String>(2)?,
                f.get::<_, i64>(3)?,
                f.get::<_, String>(4)?,
                f.get::<_, i64>(5)?,
                f.get::<_, i64>(6)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for fila in filas {
        let (id, user_id, titulo, archivada, actualizada_en, mensajes, turnos) =
            fila.map_err(|e| e.to_string())?;
        out.push(ConversacionListada {
            id,
            user_id,
            titulo,
            archivada: archivada != 0,
            actualizada_en,
            mensajes: u32::try_from(mensajes.max(0)).unwrap_or(u32::MAX),
            turnos: u32::try_from(turnos.max(0)).unwrap_or(u32::MAX),
        });
    }
    Ok(out)
}

fn a_uuid(s: String) -> Result<Uuid, String> {
    Uuid::parse_str(s.trim()).map_err(|e| format!("uuid inválido '{s}': {e}"))
}

fn a_fecha(s: String) -> Result<DateTime<Utc>, String> {
    DateTime::parse_from_rfc3339(&s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| format!("fecha inválida '{s}': {e}"))
}

pub(super) fn leer_metadatos(
    conn: &Connection,
    id: Uuid,
) -> Result<Option<MetadatosExportados>, String> {
    type FilaMeta = (
        String,
        String,
        i64,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    );
    let fila: Option<FilaMeta> = conn
        .query_row(
            "SELECT user_id, titulo, archivada, creada_en, actualizada_en, workspace_id,
                    meta_texto, meta_iniciada_en, meta_pausada_en, meta_logros,
                    compactado_en, resumen_compactado
             FROM conversaciones WHERE id = ?1",
            params![id.as_hyphenated().to_string()],
            |f| {
                Ok((
                    f.get(0)?,
                    f.get(1)?,
                    f.get(2)?,
                    f.get(3)?,
                    f.get(4)?,
                    f.get(5)?,
                    f.get(6)?,
                    f.get(7)?,
                    f.get(8)?,
                    f.get(9)?,
                    f.get(10)?,
                    f.get(11)?,
                ))
            },
        )
        .optional()
        .map_err(|e| e.to_string())?;
    let Some((
        user_id,
        titulo,
        archivada,
        creada_en,
        actualizada_en,
        workspace_id,
        meta_texto,
        meta_iniciada_en,
        meta_pausada_en,
        meta_logros,
        compactado_en,
        resumen_compactado,
    )) = fila
    else {
        return Ok(None);
    };
    Ok(Some(MetadatosExportados {
        user_id: a_uuid(user_id)?,
        titulo,
        archivada: archivada != 0,
        creada_en,
        actualizada_en,
        workspace_id: workspace_id.map(a_uuid).transpose()?,
        meta_texto,
        meta_iniciada_en,
        meta_pausada_en,
        meta_logros: meta_logros.unwrap_or_else(|| "[]".into()),
        compactado_en,
        resumen_compactado,
    }))
}

pub(super) fn leer_turnos(conn: &Connection, id: Uuid) -> Result<Vec<TurnoFila>, String> {
    type FilaTurno = (
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        i64,
        i64,
        i64,
        i64,
        Option<String>,
        Option<String>,
    );
    let mut stmt = conn
        .prepare(
            "SELECT id, creado_en, estado, provider, modelo, tokens_prompt,
                    tokens_complecion, tools_ejecutadas, duracion_ms, error, resumen
             FROM turnos WHERE conversacion_id = ?1
             ORDER BY creado_en ASC, rowid ASC",
        )
        .map_err(|e| e.to_string())?;
    let filas = stmt
        .query_map(params![id.as_hyphenated().to_string()], |f| {
            Ok((
                f.get(0)?,
                f.get(1)?,
                f.get(2)?,
                f.get(3)?,
                f.get(4)?,
                f.get(5)?,
                f.get(6)?,
                f.get(7)?,
                f.get(8)?,
                f.get(9)?,
                f.get(10)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for fila in filas {
        let (
            id_turno,
            creado_en,
            estado,
            provider,
            modelo,
            tokens_prompt,
            tokens_complecion,
            tools_ejecutadas,
            duracion_ms,
            error,
            resumen,
        ): FilaTurno = fila.map_err(|e| e.to_string())?;
        out.push(TurnoFila {
            id: a_uuid(id_turno)?,
            creado_en: a_fecha(creado_en)?,
            estado,
            provider,
            modelo,
            tokens_prompt: tokens_prompt.max(0) as u32,
            tokens_complecion: tokens_complecion.max(0) as u32,
            tools_ejecutadas: tools_ejecutadas.max(0) as u32,
            duracion_ms: duracion_ms.max(0) as u64,
            error,
            resumen,
        });
    }
    Ok(out)
}

pub(super) fn leer_mensajes(conn: &Connection, id: Uuid) -> Result<Vec<MensajeFila>, String> {
    type FilaMensaje = (String, String, String, String);
    let mut stmt = conn
        .prepare(
            "SELECT id, rol, contenido, creado_en FROM mensajes
             WHERE conversacion_id = ?1 ORDER BY creado_en ASC, rowid ASC",
        )
        .map_err(|e| e.to_string())?;
    let filas = stmt
        .query_map(params![id.as_hyphenated().to_string()], |f| {
            Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for fila in filas {
        let (id_mensaje, rol, contenido, creado_en): FilaMensaje =
            fila.map_err(|e| e.to_string())?;
        out.push(MensajeFila {
            id: a_uuid(id_mensaje)?,
            rol,
            contenido,
            creado_en: a_fecha(creado_en)?,
        });
    }
    Ok(out)
}

pub(super) fn leer_acciones(conn: &Connection, id: Uuid) -> Result<Vec<AccionFila>, String> {
    type FilaAccion = (
        String,
        i64,
        String,
        i64,
        String,
        Option<String>,
        Option<String>,
        String,
    );
    let mut stmt = conn
        .prepare(
            "SELECT a.turno_id, a.id, a.tool, a.ok, a.resumen, a.argumentos_json,
                    a.diff, COALESCE(a.creado_en, '')
             FROM acciones a JOIN turnos t ON t.id = a.turno_id
             WHERE t.conversacion_id = ?1 ORDER BY a.id",
        )
        .map_err(|e| e.to_string())?;
    let filas = stmt
        .query_map(params![id.as_hyphenated().to_string()], |f| {
            Ok((
                f.get(0)?,
                f.get(1)?,
                f.get(2)?,
                f.get(3)?,
                f.get(4)?,
                f.get(5)?,
                f.get(6)?,
                f.get(7)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for fila in filas {
        let (turno_id, id_accion, tool, ok, resumen, argumentos_json, diff, creado_en): FilaAccion =
            fila.map_err(|e| e.to_string())?;
        out.push(AccionFila {
            turno_id: a_uuid(turno_id)?,
            id: id_accion,
            tool,
            ok: ok != 0,
            resumen,
            argumentos_json,
            diff,
            creado_en,
        });
    }
    Ok(out)
}

pub(super) fn leer_eventos(conn: &Connection, id: Uuid) -> Result<Vec<EventoFila>, String> {
    type FilaEvento = (String, i64, String, String, String);
    let mut stmt = conn
        .prepare(
            "SELECT e.turno_id, e.id, e.tipo, e.payload_json, e.creado_en
             FROM eventos_turno e JOIN turnos t ON t.id = e.turno_id
             WHERE t.conversacion_id = ?1 ORDER BY e.id",
        )
        .map_err(|e| e.to_string())?;
    let filas = stmt
        .query_map(params![id.as_hyphenated().to_string()], |f| {
            Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?, f.get(4)?))
        })
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for fila in filas {
        let (turno_id, id_evento, tipo, payload_json, creado_en): FilaEvento =
            fila.map_err(|e| e.to_string())?;
        out.push(EventoFila {
            turno_id: a_uuid(turno_id)?,
            id: id_evento,
            tipo,
            payload_json,
            creado_en,
        });
    }
    Ok(out)
}
