//! [V101] Pruebas del agregado `GET/PATCH /ajustes` (`24CA-1` C5):
//! `[sentinela]` desde `glory-harness.toml` con interruptor persistido,
//! permisos guardados, memorias del ámbito activo y meta de la conversación.

use super::plan::{pedir, responder};
use super::*;
use axum::http::{Method, StatusCode};
use glory_harness_core::permiso::Permiso;
use glory_harness_core::ports::{AgentPersistence, AmbitoMemoria, MemoriaEntrada};
use glory_harness_core::regla::ReglaPermiso;

#[tokio::test]
async fn ajustes_agrega_entorno_y_toggle_de_sentinela() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let area = std::env::temp_dir().join(format!("gh-web-ajustes-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&area).expect("área temporal");
    std::fs::write(
        area.join("glory-harness.toml"),
        "[sentinela]\nhabilitada = true\npre_done = true\n\n[[sentinela.reglas]]\nbinario = \"ssh\"\nmotivo = \"sin ssh\"\nsugerencia = \"usa sentinela\"\n",
    )
    .expect("toml");
    let (persistencia, user_id) = {
        let mut g = sesion.comun.lock().await;
        g.workspace = area.to_string_lossy().to_string();
        (Arc::clone(&g.persistencia), g.user_id)
    };
    crate::servicio::reglas_permiso::guardar_regla(
        &persistencia,
        ReglaPermiso::nueva("comando:seguro", "**", Permiso::Allow),
    )
    .expect("regla");
    let memoria: Arc<dyn AgentPersistence> = persistencia.clone();
    memoria
        .memoria_upsert(
            user_id,
            AmbitoMemoria::Global,
            &MemoriaEntrada::nueva(
                "build-colab".into(),
                "usar colab para el build".into(),
                "prueba".into(),
            ),
        )
        .await
        .expect("memoria");
    let (status, _) =
        super::parchear_meta(&state, &sid, serde_json::json!({ "meta": "Cerrar C5" })).await;
    assert_eq!(status, StatusCode::OK);

    let (status, cuerpo) =
        responder(&state, pedir(&state, &sid, Method::GET, "/ajustes", None)).await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    let a = &cuerpo["ajustes"];
    assert_eq!(a["sentinela"]["habilitada"], true, "{a}");
    assert_eq!(a["sentinela_origen"], "glory-harness.toml");
    assert_eq!(a["sentinela"]["pre_done"], true);
    assert_eq!(a["sentinela"]["reglas"][0]["binario"], "ssh");
    assert_eq!(a["permisos"][0]["categoria"], "comando:seguro");
    assert_eq!(a["permisos"][0]["accion"], "allow");
    assert_eq!(a["hooks"]["pre_compact"], Value::Null);
    assert_eq!(a["mcp"].as_array().map(Vec::len), Some(0));
    assert_eq!(a["memorias"]["ambito"], "global");
    assert_eq!(a["memorias"]["total"], 1);
    assert_eq!(a["memorias"]["entradas"][0]["clave"], "build-colab");
    assert_eq!(a["meta"]["texto"], "Cerrar C5");

    // PATCH: apaga el interruptor → persiste y reconstruye el runtime.
    let (status, cuerpo) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::PATCH,
            "/ajustes",
            Some(serde_json::json!({ "sentinela_habilitada": false })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["ajustes"]["sentinela"]["habilitada"], false);
    assert_eq!(cuerpo["ajustes"]["sentinela_origen"], "panel");
    {
        let g = sesion.comun.lock().await;
        assert!(!g.runtime.turno_config.sentinela.habilitada);
        assert_eq!(
            g.persistencia
                .config_leer("sentinela_habilitada")
                .expect("leer")
                .as_deref(),
            Some("0")
        );
    }

    // PATCH: quitar la regla guardada → lista vacía y runtime reconstruido.
    let (status, cuerpo) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::PATCH,
            "/ajustes",
            Some(serde_json::json!({
                "quitar_permiso": { "categoria": "comando:seguro", "patron": "**" }
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["ajustes"]["permisos"].as_array().map(Vec::len), Some(0));
    assert!(crate::servicio::reglas_permiso::leer_reglas(&persistencia).is_empty());

    // PATCH vacío → 400 sin tocar nada.
    let (status, error) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::PATCH,
            "/ajustes",
            Some(serde_json::json!({})),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["code"], "peticion_invalida");
    let _ = std::fs::remove_dir_all(&area);
}

#[tokio::test]
async fn ajustes_sin_config_usa_defecto_desactivado() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let area = std::env::temp_dir().join(format!("gh-web-ajustes-limpio-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&area).expect("área temporal");
    sesion.comun.lock().await.workspace = area.to_string_lossy().to_string();
    let (status, cuerpo) =
        responder(&state, pedir(&state, &sid, Method::GET, "/ajustes", None)).await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    let a = &cuerpo["ajustes"];
    assert_eq!(a["sentinela"]["habilitada"], false);
    assert_eq!(a["sentinela_origen"], "defecto");
    assert_eq!(a["permisos"].as_array().map(Vec::len), Some(0));
    assert_eq!(a["memorias"]["total"], 0);
    assert_eq!(a["meta"]["texto"], Value::Null);
    let _ = std::fs::remove_dir_all(&area);
}
