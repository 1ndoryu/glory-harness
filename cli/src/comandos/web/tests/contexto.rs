//! [V99] Pruebas de `GET /contexto` y del umbral de auto-compactación
//! (`PATCH /config {pct_compactar}`) en el modo web (`24CA-1` C3).

use super::plan::{pedir, responder};
use super::*;
use axum::http::{Method, StatusCode};
use glory_harness_core::ports::MensajePersistido;
use glory_harness_core::PersistenciaTurnos;

#[tokio::test]
async fn contexto_fixture_mide_system_tools_y_mensajes() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;

    let (status, vacio) = responder(&state, pedir(&state, &sid, Method::GET, "/contexto", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(vacio["ok"], true);
    assert_eq!(vacio["max_ventana"], 150_000);
    assert!(vacio["system_instrucciones"].as_u64().unwrap_or(0) > 0);
    assert!(vacio["definiciones_tools"].as_u64().unwrap_or(0) > 0);
    assert_eq!(vacio["mensajes"], 0);
    assert_eq!(vacio["pct_compactar"], 0.8);
    assert!((vacio["umbral_pct"].as_f64().unwrap_or(0.0) - 80.0).abs() < 0.01);

    let (comun, conv) = {
        let g = sesion.comun.lock().await;
        (g.clone(), sesion.conversacion_id.lock().await.expect("conv"))
    };
    let ahora = chrono::Utc::now();
    for (rol, contenido, delta) in [
        ("user", "hola mundo", 2i64),
        ("assistant", "respuesta larga del agente", 1),
    ] {
        comun
            .persistencia
            .guardar_mensaje(&MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: rol.into(),
                contenido: contenido.into(),
                creado_en: ahora - chrono::Duration::seconds(delta),
            })
            .await
            .expect("guardar mensaje");
    }
    let ruta = format!("/contexto?conversacion_id={conv}");
    let (status, con_mensajes) =
        responder(&state, pedir(&state, &sid, Method::GET, &ruta, None)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(con_mensajes["mensajes"].as_u64().unwrap_or(0) > 0);
    assert!(
        con_mensajes["total_entrada"].as_u64().unwrap_or(0)
            > vacio["total_entrada"].as_u64().unwrap_or(0)
    );

    let ajena = format!("/contexto?conversacion_id={}", Uuid::new_v4());
    let (status, cuerpo) = responder(&state, pedir(&state, &sid, Method::GET, &ajena, None)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(cuerpo["code"], "no_encontrado");
}

#[tokio::test]
async fn pct_compactar_valida_persiste_y_reconfigura() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;

    let (status, cuerpo) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::PATCH,
            "/config",
            Some(serde_json::json!({ "pct_compactar": 0.9 })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    assert_eq!(cuerpo["config"]["pct_compactar"], 0.9);
    {
        let g = sesion.comun.lock().await;
        assert!((g.runtime.turno_config.contexto.pct_compactar - 0.9).abs() < 1e-4);
        let guardado = g
            .persistencia
            .config_leer("contexto_pct_compactar")
            .expect("config leer");
        assert_eq!(guardado.as_deref(), Some("0.9"));
    }
    let (status, ctx) = responder(&state, pedir(&state, &sid, Method::GET, "/contexto", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ctx["pct_compactar"], 0.9);
    assert!((ctx["umbral_pct"].as_f64().unwrap_or(0.0) - 90.0).abs() < 0.01);

    // Fuera de rango: 400 sin tocar la config vigente.
    for malo in [0.2, 1.5] {
        let (status, cuerpo) = responder(
            &state,
            pedir(
                &state,
                &sid,
                Method::PATCH,
                "/config",
                Some(serde_json::json!({ "pct_compactar": malo })),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(cuerpo["code"], "peticion_invalida");
    }
    let (_, config) = responder(&state, pedir(&state, &sid, Method::GET, "/config", None)).await;
    assert_eq!(config["config"]["pct_compactar"], 0.9);

    // 0.6 queda por debajo del piso de ventana pequeña (0.75): se guarda, pero
    // el disparo efectivo sigue en 75%.
    let (status, cuerpo) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::PATCH,
            "/config",
            Some(serde_json::json!({ "pct_compactar": 0.6 })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{cuerpo}");
    let (_, ctx) = responder(&state, pedir(&state, &sid, Method::GET, "/contexto", None)).await;
    assert_eq!(ctx["pct_compactar"], 0.6);
    assert!((ctx["umbral_pct"].as_f64().unwrap_or(0.0) - 75.0).abs() < 0.01);
}
