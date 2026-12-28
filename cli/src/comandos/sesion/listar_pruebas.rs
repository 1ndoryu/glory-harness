//! Pruebas de `session list --todas` (listado global con huérfanas).

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use glory_harness_core::ports::{PersistenciaTurnos, TurnoPersistido};
use rusqlite::Connection;
use uuid::Uuid;

use super::consultas::listar_todas;
use crate::persistencia_sqlite::PersistenciaSqlite;

fn fecha(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("fecha RFC3339")
        .with_timezone(&Utc)
}

fn ruta_temp() -> PathBuf {
    std::env::temp_dir().join(format!("glory-listar-{}.db", Uuid::new_v4()))
}

fn limpiar(ruta: &Path) {
    let _ = std::fs::remove_file(ruta);
    for sufijo in ["-wal", "-shm"] {
        let mut p = ruta.as_os_str().to_os_string();
        p.push(sufijo);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

fn turno(id: Uuid, conv: Uuid, user: Uuid, creado: &str) -> TurnoPersistido {
    TurnoPersistido {
        id,
        conversacion_id: conv,
        user_id: user,
        estado: "ok".into(),
        resumen: Some("resumen".into()),
        creado_en: fecha(creado),
        provider: None,
        modelo: None,
        tokens_prompt: 0,
        tokens_complecion: 0,
        tools_ejecutadas: 0,
        duracion_ms: 0,
        error: None,
    }
}

fn mensaje(
    conv: Uuid,
    rol: &str,
    contenido: &str,
    creado: &str,
) -> glory_harness_core::ports::MensajePersistido {
    glory_harness_core::ports::MensajePersistido {
        id: Uuid::new_v4(),
        conversacion_id: conv,
        rol: rol.into(),
        contenido: contenido.into(),
        creado_en: fecha(creado),
    }
}

#[tokio::test]
async fn listar_todas_incluye_usuarios_y_huerfanas() {
    let ruta = ruta_temp();
    let bd = PersistenciaSqlite::abrir(&ruta).expect("BD");
    let user_a = Uuid::new_v4();
    let user_b = Uuid::new_v4();
    let conv_a = bd.conversacion_crear(user_a, "de A").expect("conv A");
    let conv_b = bd.conversacion_crear(user_b, "de B").expect("conv B");
    bd.guardar_mensaje(&mensaje(conv_a, "user", "hola", "2026-12-27T10:00:00Z"))
        .await
        .expect("msg A");
    bd.guardar_turno(&turno(
        Uuid::new_v4(),
        conv_a,
        user_a,
        "2026-12-27T10:00:05Z",
    ))
    .await
    .expect("turno A");
    /* Huérfana: mensajes y turnos sin fila en `conversaciones`. */
    let huerfana = Uuid::new_v4();
    bd.guardar_mensaje(&mensaje(
        huerfana,
        "user",
        "perdida",
        "2026-12-27T11:00:00Z",
    ))
    .await
    .expect("msg huérfana");
    bd.guardar_turno(&turno(
        Uuid::new_v4(),
        huerfana,
        user_a,
        "2026-12-27T11:00:05Z",
    ))
    .await
    .expect("turno huérfana");
    /* `conversacion_crear` sella `actualizada_en` con la hora real: se fija a
     * mano para que el orden del listado sea determinista. */
    let conn = Connection::open(&ruta).expect("conn");
    conn.execute(
        "UPDATE conversaciones SET actualizada_en = ?1 WHERE id = ?2",
        rusqlite::params!["2026-12-27T09:00:00Z", conv_a.as_hyphenated().to_string()],
    )
    .expect("fecha A");
    conn.execute(
        "UPDATE conversaciones SET actualizada_en = ?1 WHERE id = ?2",
        rusqlite::params!["2026-12-27T12:00:00Z", conv_b.as_hyphenated().to_string()],
    )
    .expect("fecha B");
    let lista = listar_todas(&conn).expect("listado");
    assert_eq!(lista.len(), 3, "dos de usuarios + una huérfana");
    let user_b_txt = user_b.as_hyphenated().to_string();
    assert_eq!(
        lista[0].id,
        conv_b.as_hyphenated().to_string(),
        "más reciente primero"
    );
    assert_eq!(lista[0].user_id.as_deref(), Some(user_b_txt.as_str()));
    assert_eq!(lista[0].titulo, "de B");
    assert_eq!((lista[0].mensajes, lista[0].turnos), (0, 0));
    assert_eq!(lista[1].id, huerfana.as_hyphenated().to_string());
    assert_eq!(lista[1].user_id, None, "huérfana sin usuario");
    assert_eq!((lista[1].mensajes, lista[1].turnos), (1, 1));
    assert_eq!(lista[2].id, conv_a.as_hyphenated().to_string());
    assert_eq!((lista[2].mensajes, lista[2].turnos), (1, 1));
    drop(conn);
    drop(bd);
    limpiar(&ruta);
}

#[test]
fn listar_todas_vacia() {
    let ruta = ruta_temp();
    let bd = PersistenciaSqlite::abrir(&ruta).expect("BD");
    let conn = Connection::open(&ruta).expect("conn");
    let lista = listar_todas(&conn).expect("listado");
    assert!(lista.is_empty());
    drop(conn);
    drop(bd);
    limpiar(&ruta);
}
