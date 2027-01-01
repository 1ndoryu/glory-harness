//! Pruebas de exportación exacta de conversaciones ([26CA-3]).

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use glory_harness_core::ports::{
    AccionAuditable, PersistenciaAuditoria, PersistenciaTurnos, TurnoPersistido,
};
use rusqlite::Connection;
use uuid::Uuid;

use super::exportar::*;
use crate::persistencia_sqlite::PersistenciaSqlite;

fn fecha(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("fecha RFC3339")
        .with_timezone(&Utc)
}

fn ruta_temp() -> PathBuf {
    std::env::temp_dir().join(format!("glory-export-{}.db", Uuid::new_v4()))
}

fn limpiar(ruta: &Path) {
    let _ = std::fs::remove_file(ruta);
    for sufijo in ["-wal", "-shm"] {
        let mut p = ruta.as_os_str().to_os_string();
        p.push(sufijo);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

fn turno(id: Uuid, conv: Uuid, user: Uuid, creado: &str, resumen: &str) -> TurnoPersistido {
    TurnoPersistido {
        id,
        conversacion_id: conv,
        user_id: user,
        estado: "ok".into(),
        resumen: Some(resumen.into()),
        creado_en: fecha(creado),
        provider: Some("opencode-go".into()),
        modelo: Some("hy4-flash".into()),
        tokens_prompt: 10,
        tokens_complecion: 2,
        tools_ejecutadas: 1,
        duracion_ms: 100,
        error: None,
    }
}

fn mensaje(conv: Uuid, rol: &str, contenido: &str, creado: &str) -> glory_harness_core::ports::MensajePersistido {
    glory_harness_core::ports::MensajePersistido {
        id: Uuid::new_v4(),
        conversacion_id: conv,
        rol: rol.into(),
        contenido: contenido.into(),
        creado_en: fecha(creado),
    }
}

#[tokio::test]
async fn exportar_conversacion_incluye_turnos_peticiones_tools_y_reasoning() {
    let ruta = ruta_temp();
    let bd = PersistenciaSqlite::abrir(&ruta).expect("BD");
    let user = Uuid::new_v4();
    let conv = bd.conversacion_crear(user, "fixture export").expect("conv");
    let t1 = Uuid::new_v4();
    let t2 = Uuid::new_v4();
    bd.guardar_turno(&turno(
        t1,
        conv,
        user,
        "2026-12-27T10:00:00Z",
        "resumen turno 1",
    ))
    .await
    .expect("turno 1");
    bd.guardar_turno(&turno(
        t2,
        conv,
        user,
        "2026-12-27T10:01:00Z",
        "resumen turno 2",
    ))
    .await
    .expect("turno 2");
    bd.guardar_mensaje(&mensaje(
        conv,
        "user",
        "pregunta uno",
        "2026-12-27T09:59:50Z",
    ))
    .await
    .expect("user 1");
    bd.guardar_mensaje(&mensaje(
        conv,
        "reasoning",
        "pienso",
        "2026-12-27T10:00:00Z",
    ))
    .await
    .expect("reasoning 1");
    bd.guardar_mensaje(&mensaje(
        conv,
        "assistant",
        "respuesta uno",
        "2026-12-27T10:00:00Z",
    ))
    .await
    .expect("assistant 1");
    bd.guardar_mensaje(&mensaje(
        conv,
        "assistant",
        "respuesta dos",
        "2026-12-27T10:01:00Z",
    ))
    .await
    .expect("assistant 2");
    bd.registrar_accion(&AccionAuditable {
        turno_id: t1,
        tool: "file_read".into(),
        ok: true,
        resumen: "leyó 3 líneas".into(),
        argumentos_json: Some("{\"ruta\":\"a.txt\"}".into()),
        diff: None,
        salida: Some("contenido de a.txt".into()),
    })
    .await
    .expect("accion");
    bd.evento_turno_registrar(t1, "tool_start", "{\"tipo\":\"tool_start\"}")
        .expect("evento");

    let conn = Connection::open(&ruta).expect("conn");
    let export = exportar_conversacion(&conn, conv).expect("export");
    assert_eq!(
        export.metadatos.as_ref().map(|m| m.titulo.as_str()),
        Some("fixture export")
    );
    assert_eq!(export.turnos.len(), 2);
    let primero = &export.turnos[0];
    assert_eq!(primero.peticion_usuario.fuente, "mensajes");
    assert_eq!(primero.peticion_usuario.texto, "pregunta uno");
    assert!(!primero.peticion_usuario.truncada);
    assert_eq!(primero.razonamientos, vec!["pienso"]);
    assert_eq!(primero.respuestas, vec!["respuesta uno"]);
    assert_eq!(primero.acciones.len(), 1);
    assert_eq!(primero.acciones[0].tool, "file_read");
    assert_eq!(primero.eventos.len(), 1);
    let segundo = &export.turnos[1];
    assert_eq!(segundo.peticion_usuario.fuente, "turno_resumen");
    assert_eq!(segundo.peticion_usuario.texto, "resumen turno 2");
    assert_eq!(segundo.respuestas, vec!["respuesta dos"]);
    assert!(export.mensajes_sin_turno.is_empty());
    let peticiones = export
        .turnos
        .iter()
        .filter(|t| !t.peticion_usuario.texto.is_empty())
        .count();
    assert_eq!(peticiones, 2);
    drop(conn);
    drop(bd);
    limpiar(&ruta);
}

#[tokio::test]
async fn exportar_conversacion_huerfana_sin_metadatos() {
    let ruta = ruta_temp();
    let bd = PersistenciaSqlite::abrir(&ruta).expect("BD");
    let user = Uuid::new_v4();
    let conv = Uuid::new_v4();
    let t = Uuid::new_v4();
    bd.guardar_turno(&turno(
        t,
        conv,
        user,
        "2026-12-27T10:00:00Z",
        "petición huérfana",
    ))
    .await
    .expect("turno");
    bd.guardar_mensaje(&mensaje(
        conv,
        "assistant",
        "respuesta",
        "2026-12-27T10:00:00Z",
    ))
    .await
    .expect("assistant");
    let conn = Connection::open(&ruta).expect("conn");
    let export = exportar_conversacion(&conn, conv).expect("export");
    assert!(export.metadatos.is_none());
    assert_eq!(export.turnos.len(), 1);
    assert_eq!(export.turnos[0].peticion_usuario.texto, "petición huérfana");
    assert_eq!(export.turnos[0].peticion_usuario.fuente, "turno_resumen");
    drop(conn);
    drop(bd);
    limpiar(&ruta);
}

#[test]
fn exportar_conversacion_inexistente_devuelve_vacio() {
    let ruta = ruta_temp();
    let bd = PersistenciaSqlite::abrir(&ruta).expect("BD");
    let conn = Connection::open(&ruta).expect("conn");
    let export = exportar_conversacion(&conn, Uuid::new_v4()).expect("export");
    assert!(export.metadatos.is_none());
    assert!(export.turnos.is_empty());
    assert!(export.mensajes_sin_turno.is_empty());
    drop(conn);
    drop(bd);
    limpiar(&ruta);
}
