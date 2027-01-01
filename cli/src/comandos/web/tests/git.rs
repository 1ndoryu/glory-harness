//! [V100] Pruebas de multi-repo y acciones Git del panel `Cambios`
//! (`24CA-1` C4): descubrimiento de repos bajo el área activa, estado por
//! repo y rechazo de acciones sobre un área que no es repositorio.

use super::plan::{pedir, responder};
use super::*;
use axum::http::{Method, StatusCode};

fn area_temporal(nombre: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gh-web-git-{nombre}-{}", Uuid::new_v4()));
    std::fs::create_dir_all(dir.join("repo/.git")).expect("repo falso");
    std::fs::create_dir_all(dir.join("plano")).expect("carpeta plana");
    dir
}

#[tokio::test]
async fn git_repos_descubre_repos_y_el_estado_no_repo_es_aplicable_false() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let area = area_temporal("repos");
    sesion.comun.lock().await.workspace = area.to_string_lossy().to_string();

    let (status, cuerpo) =
        responder(&state, pedir(&state, &sid, Method::GET, "/git/repos", None)).await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    let repos = cuerpo["repos"].as_array().expect("repos");
    assert_eq!(repos.len(), 1, "{cuerpo}");
    assert_eq!(repos[0]["nombre"], "repo");
    assert_eq!(repos[0]["ruta"], "repo");
    assert_eq!(repos[0]["prefijo"], "repo");

    // El `.git` vacío no es un repositorio real: el estado lo dice sin error.
    let (status, estado) = responder(
        &state,
        pedir(&state, &sid, Method::GET, "/git/estado?ruta=repo", None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{estado}");
    assert_eq!(estado["aplicable"], false);
    assert!(estado["mensaje"]
        .as_str()
        .unwrap_or("")
        .contains("no es un repositorio"));

    // La raíz (el área) tampoco es repo.
    let (status, raiz) = responder(&state, pedir(&state, &sid, Method::GET, "/git/estado", None)).await;
    assert_eq!(status, StatusCode::OK, "{raiz}");
    assert_eq!(raiz["aplicable"], false);

    // Ruta fuera del área o con `..`: 400.
    for mala in ["../fuera", "/absoluta", "repo/../plano"] {
        let ruta = format!("/git/estado?ruta={mala}");
        let (status, error) = responder(&state, pedir(&state, &sid, Method::GET, &ruta, None)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{error}");
        assert_eq!(error["code"], "ruta_invalida");
    }
    let _ = std::fs::remove_dir_all(&area);
}

#[tokio::test]
async fn git_accion_rechaza_acciones_invalidas_y_areas_sin_repo() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let area = area_temporal("accion");
    sesion.comun.lock().await.workspace = area.to_string_lossy().to_string();

    let (status, cuerpo) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::POST,
            "/git/accion",
            Some(serde_json::json!({ "accion": "commit", "rutas": ["a.rs"] })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{cuerpo}");
    assert_eq!(cuerpo["code"], "peticion_invalida");

    for accion in ["preparar", "quitar", "revertir"] {
        let (status, cuerpo) = responder(
            &state,
            pedir(
                &state,
                &sid,
                Method::POST,
                "/git/accion",
                Some(serde_json::json!({ "accion": accion, "rutas": ["a.rs"], "ruta": "repo" })),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{cuerpo}");
        assert_eq!(cuerpo["code"], "no_aplicable", "{cuerpo}");
    }
    let _ = std::fs::remove_dir_all(&area);
}
