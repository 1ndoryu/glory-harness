//! Subcomando `session` ([069A-2]): gestiona las conversaciones durables del
//! CLI (`list`/`ver`/`resume`/`borrar`) sobre la misma BD sqlite y `user_id`
//! estable que `chat` usa desde 069A-2. `resume` recompone el contexto
//! (mensajes → transcripción de export) y abre el REPL sobre esa conversación.

use std::sync::Arc;

use chrono::DateTime;
use glory_harness_core::PersistenciaTurnos;
use uuid::Uuid;

use crate::persistencia_sqlite::{InfoConversacion, PersistenciaSqlite, UsoTurnoRecuperado};
use crate::run::{abrir_tiendas_durables, OpcionesRun};

mod consultas;
mod exportar;
use exportar::{exportar_conversacion, AccionExportada, ExportConversacion};

#[cfg(test)]
mod exportar_pruebas;
#[cfg(test)]
mod listar_pruebas;

/// Resultado del subcomando `session`: `Uso` = error de argumentos (exit 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SalidaSesion {
    Ok,
    Uso,
}

/// `glory-harness session <list|ver|export|resume|borrar> [args]`.
pub async fn sesion(args: &[String], opciones: OpcionesRun) -> Result<SalidaSesion, String> {
    let accion = args
        .first()
        .map(String::as_str)
        .ok_or_else(|| {
            "uso: glory-harness session <list|ver|export|resume|borrar> [id]".to_string()
        })?;
    // `resume` necesita las opciones de provider/modelo para el REPL; el
    // resto solo toca la BD (las ignora).
    match accion {
        "list" | "listar" => accion_listar(args).await.map(|()| SalidaSesion::Ok),
        "ver" | "show" => accion_ver(args).await,
        "export" | "exportar" => accion_exportar(args).await,
        "resume" | "retomar" => accion_resume(args, opciones).await,
        "borrar" | "rm" | "delete" => accion_borrar(args),
        otra => Err(format!(
            "session: acción desconocida '{otra}' (list|ver|export|resume|borrar)"
        )),
    }
}

/// Abre la tienda durable compartida (misma que `chat`/`schedule`).
fn abrir() -> Result<(Arc<PersistenciaSqlite>, Uuid), String> {
    abrir_tiendas_durables()
}

/// Exporta en un hilo bloqueante (rusqlite es síncrono) usando una conexión
/// de solo lectura; no toca el estado de la tienda durable.
async fn exportar_en_bloqueo(id: Uuid) -> Result<ExportConversacion, String> {
    let ruta = PersistenciaSqlite::ruta_bd_app()
        .ok_or_else(|| "sin directorio de app para la BD (APPDATA/HOME ausente)".to_string())?;
    tokio::task::spawn_blocking(move || {
        let conn = rusqlite::Connection::open(&ruta).map_err(|e| e.to_string())?;
        exportar_conversacion(&conn, id)
    })
    .await
    .map_err(|e| format!("la exportación abortó: {e}"))?
}

/// Extrae el id de conversación del argumento 2 (`session <acción> <id>`);
/// un id ausente o mal formado es error de uso (exit 2), no fallo interno.
/// No imprime: el uso lo imprime el llamador una sola vez.
fn extraer_id(args: &[String]) -> Result<Uuid, SalidaSesion> {
    args.get(1)
        .and_then(|s| Uuid::parse_str(s.trim()).ok())
        .ok_or(SalidaSesion::Uso)
}

/// La conversación debe existir y ser del usuario estable (una ajena se
/// rechaza sin revelar nada más: mismo error que si no existiera).
fn conversacion_propia(
    tiendas: &PersistenciaSqlite,
    user_id: Uuid,
    id: Uuid,
) -> Result<InfoConversacion, String> {
    tiendas
        .conversaciones_listar(user_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("la conversación {id} no existe"))
}

/// `session list [--todas]`: una línea por conversación (recientes primero).
/// Sin `--todas` lista solo las del usuario estable; con `--todas` incluye
/// las de todos los usuarios y las huérfanas (sin fila en `conversaciones`).
async fn accion_listar(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "--todas") {
        return listar_todas().await;
    }
    let (tiendas, user_id) = abrir()?;
    let lista = tiendas
        .conversaciones_listar(user_id)
        .map_err(|e| e.to_string())?;
    if lista.is_empty() {
        println!("(sin conversaciones; `chat` crea la primera)");
        return Ok(());
    }
    for c in &lista {
        let estado = if c.archivada { "arch" } else { "activa" };
        let mensajes = tiendas
            .listar_mensajes(c.id)
            .await
            .map(|m| m.len())
            .unwrap_or(0);
        println!(
            "{} [{}] \"{}\" ({} msgs, {})",
            c.id.as_hyphenated(),
            estado,
            c.titulo,
            mensajes,
            c.actualizada_en.format("%d-%m %H:%M"),
        );
    }
    Ok(())
}

/// Listado global (`--todas`): abre la BD en solo lectura en un hilo
/// bloqueante (rusqlite es síncrono) y no toca el estado de la tienda.
async fn listar_todas() -> Result<(), String> {
    let ruta = PersistenciaSqlite::ruta_bd_app()
        .ok_or_else(|| "sin directorio de app para la BD (APPDATA/HOME ausente)".to_string())?;
    let lista = tokio::task::spawn_blocking(move || {
        let conn = rusqlite::Connection::open(&ruta).map_err(|e| e.to_string())?;
        consultas::listar_todas(&conn)
    })
    .await
    .map_err(|e| format!("el listado abortó: {e}"))??;
    if lista.is_empty() {
        println!("(sin conversaciones)");
        return Ok(());
    }
    for c in &lista {
        imprimir_listada(c);
    }
    Ok(())
}

/// Una línea de `session list --todas`: las huérfanas se marcan y no llevan
/// `user=` porque no tienen fila en `conversaciones`.
fn imprimir_listada(c: &consultas::ConversacionListada) {
    let fecha = DateTime::parse_from_rfc3339(&c.actualizada_en)
        .map(|d| d.format("%d-%m %H:%M").to_string())
        .unwrap_or_else(|_| c.actualizada_en.clone());
    match &c.user_id {
        Some(user) => println!(
            "{} [{}] \"{}\" ({} msgs, {} turnos, {}) user={}",
            c.id,
            if c.archivada { "arch" } else { "activa" },
            c.titulo,
            c.mensajes,
            c.turnos,
            fecha,
            user,
        ),
        None => println!(
            "{} [huérfana] (sin fila en conversaciones) ({} msgs, {} turnos, {})",
            c.id, c.mensajes, c.turnos, fecha,
        ),
    }
}

/// `session export <id>`: exportación exacta en JSON, sin filtro de usuario.
async fn accion_exportar(args: &[String]) -> Result<SalidaSesion, String> {
    let id = match extraer_id(args) {
        Ok(id) => id,
        Err(u) => return Ok(u),
    };
    let (_tiendas, _user_id) = abrir()?;
    let export = exportar_en_bloqueo(id).await?;
    if export.metadatos.is_none()
        && export.turnos.is_empty()
        && export.mensajes_sin_turno.is_empty()
    {
        return Err(format!("la conversación {id} no existe"));
    }
    let json = serde_json::to_string_pretty(&export).map_err(|e| e.to_string())?;
    println!("{json}");
    Ok(SalidaSesion::Ok)
}

/// `session ver <id>`: volcado legible de la misma exportación exacta.
async fn accion_ver(args: &[String]) -> Result<SalidaSesion, String> {
    let id = match extraer_id(args) {
        Ok(id) => id,
        Err(u) => return Ok(u),
    };
    let (tiendas, _user_id) = abrir()?;
    let export = exportar_en_bloqueo(id).await?;
    if export.metadatos.is_none()
        && export.turnos.is_empty()
        && export.mensajes_sin_turno.is_empty()
    {
        return Err(format!("la conversación {id} no existe"));
    }
    imprimir_export(&export);
    imprimir_uso(&tiendas, id);
    Ok(SalidaSesion::Ok)
}

/// Vuelca una exportación en texto legible (turnos en orden cronológico).
fn imprimir_export(export: &ExportConversacion) {
    match &export.metadatos {
        Some(meta) => println!(
            "[conversación {}] {} ({})",
            export.id,
            meta.titulo,
            if meta.archivada { "archivada" } else { "activa" }
        ),
        None => println!("[conversación {}] (sin metadatos)", export.id),
    }
    for turno in &export.turnos {
        println!(
            "\n[turno {}] {} · {} · {}/{} · {} tok ↑ / {} tok ↓ · {} tools · {} ms",
            turno.id,
            turno.creado_en,
            turno.estado,
            turno.provider.as_deref().unwrap_or("-"),
            turno.modelo.as_deref().unwrap_or("-"),
            turno.tokens_prompt,
            turno.tokens_complecion,
            turno.tools_ejecutadas,
            turno.duracion_ms
        );
        let sufijo = if turno.peticion_usuario.truncada {
            " (resumen truncado a 500 caracteres)"
        } else {
            ""
        };
        println!("[usuario] {}{}", turno.peticion_usuario.texto, sufijo);
        for r in &turno.razonamientos {
            println!("[razonamiento] {r}");
        }
        for respuesta in &turno.respuestas {
            println!("[agente] {respuesta}");
        }
        for accion in &turno.acciones {
            imprimir_accion(accion);
        }
    }
    for m in &export.mensajes_sin_turno {
        println!("[{}] {}", m.rol, m.contenido);
    }
}

/// Línea de una acción de tool y, si existe, su diff indentado.
fn imprimir_accion(accion: &AccionExportada) {
    println!(
        "  [tool] {} {}: {}",
        accion.tool,
        if accion.ok { "ok" } else { "error" },
        accion.resumen
    );
    if let Some(diff) = &accion.diff {
        if !diff.trim().is_empty() {
            println!("  [diff]\n{diff}");
        }
    }
}

/// Pie de `session ver`: tokens acumulados de los turnos persistidos de la
/// conversación (sin línea si ningún turno registró uso).
fn imprimir_uso(tiendas: &PersistenciaSqlite, id: Uuid) {
    let Ok(usos) = tiendas.usos_turno_por_conversacion(id) else {
        return;
    };
    if let Some(texto) = texto_uso(&usos) {
        println!("{texto}");
    }
}

/// Texto del pie de uso: suma tokens de los turnos; `None` si todo es 0.
fn texto_uso(usos: &[UsoTurnoRecuperado]) -> Option<String> {
    let prompt: u32 = usos.iter().map(|u| u.tokens_prompt).sum();
    let complet: u32 = usos.iter().map(|u| u.tokens_complecion).sum();
    if prompt == 0 && complet == 0 {
        return None;
    }
    Some(format!(
        "\n[uso] {} turno(s): {prompt} prompt + {complet} completion tokens",
        usos.len()
    ))
}

/// `session resume <id>`: abre el REPL sobre la conversación (el contexto se
/// recompone de sus mensajes; ver `chat_resume`).
async fn accion_resume(args: &[String], opciones: OpcionesRun) -> Result<SalidaSesion, String> {
    let id = match extraer_id(args) {
        Ok(id) => id,
        Err(u) => return Ok(u),
    };
    crate::chat::chat_resume(opciones, id).await?;
    Ok(SalidaSesion::Ok)
}

/// `session borrar <id>`: elimina la conversación propia (sin confirmación:
/// el CLI no es interactivo aquí; el operador ya escribió el id).
fn accion_borrar(args: &[String]) -> Result<SalidaSesion, String> {
    let id = match extraer_id(args) {
        Ok(id) => id,
        Err(u) => return Ok(u),
    };
    let (tiendas, user_id) = abrir()?;
    conversacion_propia(&tiendas, user_id, id)?;
    if tiendas
        .conversacion_eliminar(id, user_id)
        .map_err(|e| e.to_string())?
    {
        println!("conversación {id} borrada");
        Ok(SalidaSesion::Ok)
    } else {
        Err(format!("no se pudo borrar la conversación {id}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uso_rechaza_id_malformado() {
        let args = vec!["ver".to_string(), "no-es-uuid".to_string()];
        assert_eq!(extraer_id(&args), Err(SalidaSesion::Uso));
    }

    #[test]
    fn uso_rechaza_falta_de_id() {
        let args = vec!["borrar".to_string()];
        assert_eq!(extraer_id(&args), Err(SalidaSesion::Uso));
    }

    #[test]
    fn uso_acepta_uuid_completo() {
        let id = Uuid::new_v4();
        let args = vec!["ver".to_string(), id.to_string()];
        assert_eq!(extraer_id(&args), Ok(id));
    }
}

#[cfg(test)]
mod pruebas_uso_ver {
    use super::*;

    fn uso(prompt: u32, complet: u32) -> UsoTurnoRecuperado {
        UsoTurnoRecuperado {
            turno_en: "t".into(),
            provider: "deepseek".into(),
            modelo: "m".into(),
            tokens_prompt: prompt,
            tokens_complecion: complet,
        }
    }

    #[test]
    fn texto_uso_suma_tokens_y_omite_ceros() {
        let texto = texto_uso(&[uso(10, 2), uso(5, 3)]).unwrap();
        assert!(texto.contains("2 turno(s): 15 prompt + 5 completion tokens"));
        assert!(texto_uso(&[uso(0, 0)]).is_none());
    }
}
