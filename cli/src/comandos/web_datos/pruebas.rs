//! [079A-1 F3] Tests HTTP del hub de datos (partidos de web_datos.rs).

//! Módulo solo-test (también declarado tras `#[cfg(test)]`): el atributo
//! interno marca el fichero para analizadores por fichero.
#![cfg(test)]

use super::super::web::tests::{sesion_memoria, state_test};
use axum::{
    body::Body,
    http::{header, Request},
};
use tower::ServiceExt;

use std::sync::Arc;

use axum::http::Method;
use serde_json::Value;
use uuid::Uuid;

const COOKIE: &str = super::super::web::COOKIE_SESION;

fn peticion(
    state: &Arc<super::super::web::AppState>,
    metodo: Method,
    uri: String,
    sid: &str,
    cuerpo: Option<String>,
) -> Request<Body> {
    let mut b = Request::builder().method(metodo).uri(uri).header(
        header::COOKIE,
        // [139A-8 K9] La cookie viaja firmada con el secreto de arranque.
        format!("{COOKIE}={}", state.secreto.empaquetar(sid)),
    );
    if let Some(c) = cuerpo {
        b = b.header(header::CONTENT_TYPE, "application/json");
        b.body(Body::from(c)).unwrap()
    } else {
        b.body(Body::empty()).unwrap()
    }
}

async fn cuerpo(res: axum::response::Response) -> Value {
    serde_json::from_slice(&axum::body::to_bytes(res.into_body(), 65536).await.unwrap()).unwrap()
}

/// Ciclo CRUD: crear → listar → cargar → renombrar → archivar → eliminar.
#[tokio::test]
async fn conversaciones_ciclo_completo() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");

    // Crear (pasa a ser la actual).
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/conversations"),
            &sid,
            Some(r#"{"titulo":"Prueba web"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let creada = cuerpo(res).await;
    assert_eq!(creada["conversacion"]["titulo"], "Prueba web");
    let cid = creada["conversacion"]["id"].as_str().unwrap().to_string();

    // Listar la contiene.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::GET,
            format!("{base}/conversations"),
            &sid,
            None,
        ))
        .await
        .unwrap();
    let lista = cuerpo(res).await;
    assert!(lista["conversaciones"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == cid));

    // Cargar: historial vacío + acciones vacías.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::GET,
            format!("{base}/conversations/{cid}/messages"),
            &sid,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let carga = cuerpo(res).await;
    assert_eq!(carga["mensajes"], serde_json::json!([]));
    assert_eq!(carga["ultimo_uso"], Value::Null);

    // Renombrar + archivar en un PATCH.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/conversations/{cid}"),
            &sid,
            Some(r#"{"titulo":"Renombrada","archivada":true}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let parche = cuerpo(res).await;
    assert_eq!(parche["conversacion"]["titulo"], "Renombrada");
    assert_eq!(parche["conversacion"]["archivada"], true);

    // Eliminar la actual → crea una vacía y la devuelve.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::DELETE,
            format!("{base}/conversations/{cid}"),
            &sid,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let borrada = cuerpo(res).await;
    assert_ne!(borrada["actual"]["id"], cid);
}

#[tokio::test]
async fn conversacion_ajena_devuelve_404() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::GET,
            format!(
                "/api/v1/session/{sid}/conversations/00000000-0000-0000-0000-000000000000/messages"
            ),
            &sid,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn config_get_y_patch_validado() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");

    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(&state, Method::GET, format!("{base}/config"), &sid, None))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let cfg = cuerpo(res).await;
    assert_eq!(cfg["config"]["modo"], "predeterminado");

    // Proveedor inexistente → 400.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"provider":"inexistente"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);

    // Modo + razonamiento + ventana válidos → 200 y efectivos.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"modo":"meta","razonamiento":"low","max_ventana":20000}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let cfg2 = cuerpo(res).await;
    assert_eq!(cfg2["config"]["modo"], "meta");
    assert_eq!(cfg2["config"]["razonamiento"], "low");
    assert_eq!(cfg2["config"]["max_ventana"], 20000);

    // Ventana bajo el mínimo → 400.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"max_ventana":100}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn providers_sin_credenciales() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::GET,
            format!("/api/v1/session/{sid}/providers"),
            &sid,
            None,
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let body = cuerpo(res).await;
    let nombres: Vec<&str> = body["proveedores"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["nombre"].as_str().unwrap())
        .collect();
    assert_eq!(
        nombres,
        vec!["cerebras", "groq", "deepseek", "commandcode", "opencode-go", "vllm-sr"]
    );
    assert!(body.to_string().find("sk-").is_none());
    let opencode = body["proveedores"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["nombre"] == "opencode-go")
        .expect("opencode-go en proveedores");
    let modelos: Vec<&str> = opencode["modelos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();
    assert!(modelos.contains(&"hy4-flash"), "modelos: {modelos:?}");
}

#[tokio::test]
async fn razonamiento_none_borra_el_nivel() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"razonamiento":"high"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"razonamiento":"none"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let cfg = cuerpo(res).await;
    assert_eq!(cfg["config"]["razonamiento"], "none");
}

#[tokio::test]
async fn compactar_valida_y_responde_sin_material() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/compactar"),
            &sid,
            Some(r#"{"conversacion_id":"no-uuid"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);
    let ajeno = Uuid::new_v4();
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/compactar"),
            &sid,
            Some(format!(r#"{{"conversacion_id":"{ajeno}"}}"#)),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::NOT_FOUND);
    let cid = sesion.conversacion_id.lock().await.expect("conv anclada");
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/compactar"),
            &sid,
            Some(format!(r#"{{"conversacion_id":"{cid}"}}"#)),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let body = cuerpo(res).await;
    assert_eq!(body["compactado"], false);
    assert!(body["motivo"].as_str().is_some());
}

#[tokio::test]
async fn workspace_relativo_e_inexistente_fallan() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");

    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/workspace"),
            &sid,
            Some(r#"{"ruta":"relativa/no"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);

    // Ruta absoluta inexistente del SO de esta corrida (en Linux `C:\...` no
    // es absoluta y da 400 en vez del 404 que se prueba aqui).
    let inexistente = if cfg!(windows) {
        r"C:\no-existe-gh-test\x"
    } else {
        "/no-existe-gh-test/x"
    };
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/workspace"),
            &sid,
            Some(format!(
                r#"{{"ruta":{}}}"#,
                serde_json::to_string(inexistente).unwrap()
            )),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::NOT_FOUND);

    // Ruta real (temp del sistema): cambia y persiste.
    let real = std::env::temp_dir();
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/workspace"),
            &sid,
            Some(format!(
                r#"{{"ruta":{}}}"#,
                serde_json::to_string(&real).unwrap()
            )),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let body = cuerpo(res).await;
    // El harness puede normalizar con separador final: comparar sin él.
    let devuelto = body["workspace"]
        .as_str()
        .unwrap()
        .trim_end_matches(['\\', '/']);
    let esperado = real
        .to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_string();
    assert_eq!(devuelto, esperado);
}

#[tokio::test]
async fn config_tema_se_valida_y_persiste() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let base = format!("/api/v1/session/{sid}");

    // Sin tema guardado → null.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(&state, Method::GET, format!("{base}/config"), &sid, None))
        .await
        .unwrap();
    assert_eq!(cuerpo(res).await["config"]["tema"], Value::Null);

    // Tema inexistente → 400.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"tema":"neon"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::BAD_REQUEST);

    // Tema válido → 200 y persistido en la config efectiva.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::PATCH,
            format!("{base}/config"),
            &sid,
            Some(r#"{"tema":"oscuro"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    assert_eq!(cuerpo(res).await["config"]["tema"], "oscuro");
}

#[tokio::test]
async fn comandos_personalizados_se_listan_y_expanden_en_el_turno() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let dir = std::env::temp_dir().join(format!("glory-comandos-{}", Uuid::new_v4()));
    let comandos_dir = dir.join(".glory").join("comandos");
    std::fs::create_dir_all(&comandos_dir).unwrap();
    std::fs::write(
        comandos_dir.join("revisar.md"),
        "---\ntipo: comando\ncomando: revisar\ndescripcion: Revisa el diff\n---\nRevisa $ARGUMENTOS con lupa\n",
    )
    .unwrap();
    sesion.comun.lock().await.workspace = dir.to_string_lossy().into_owned();
    let base = format!("/api/v1/session/{sid}");

    // GET /comandos lista el comando del workspace.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(&state, Method::GET, format!("{base}/comandos"), &sid, None))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let lista = cuerpo(res).await;
    assert_eq!(lista["comandos"][0]["nombre"], "revisar");
    assert_eq!(lista["comandos"][0]["descripcion"], "Revisa el diff");

    // POST /turns con `/revisar src/app.py` persiste la plantilla expandida.
    let app = super::super::web::router(Arc::clone(&state));
    let res = app
        .oneshot(peticion(
            &state,
            Method::POST,
            format!("{base}/turns"),
            &sid,
            Some(r#"{"message":"/revisar src/app.py"}"#.into()),
        ))
        .await
        .unwrap();
    assert_eq!(res.status(), axum::http::StatusCode::OK);
    let conv = sesion.conversacion_id.lock().await.expect("conversación anclada");
    // Leer del almacén (el GET /messages devuelve 409 mientras el turno
    // recién lanzado sigue activo); preparar_turno ya persistió el mensaje.
    use glory_harness_core::PersistenciaTurnos as _;
    let comun = sesion.comun.lock().await.clone();
    let mensajes = comun.persistencia.listar_mensajes(conv).await.unwrap();
    let usuario = mensajes
        .iter()
        .find(|m| m.rol == "user")
        .expect("mensaje de usuario");
    assert_eq!(usuario.contenido, "Revisa src/app.py con lupa");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dos handles sobre el mismo fichero (WAL + busy_timeout): el modo web
/// y Tauri/CLI comparten la SQLite sin "database is locked".
#[tokio::test]
async fn sqlite_compartida_entre_dos_handles() {
    let ruta = std::env::temp_dir().join(format!("gh-web-test-{}.db", Uuid::new_v4()));
    let a = crate::PersistenciaSqlite::abrir(&ruta).expect("abrir A");
    let b = crate::PersistenciaSqlite::abrir(&ruta).expect("abrir B");
    let uid = Uuid::new_v4();
    let id_a = a.conversacion_crear(uid, "desde A").expect("crear A");
    let lista_b = b.conversaciones_listar(uid).expect("listar B");
    assert!(lista_b.iter().any(|c| c.id == id_a));
    let id_b = b.conversacion_crear(uid, "desde B").expect("crear B");
    let lista_a = a.conversaciones_listar(uid).expect("listar A");
    assert!(lista_a.iter().any(|c| c.id == id_b));
    drop(a);
    drop(b);
    let _ = std::fs::remove_file(&ruta);
    let _ = std::fs::remove_file(ruta.with_extension("db-wal"));
    let _ = std::fs::remove_file(ruta.with_extension("db-shm"));
}
