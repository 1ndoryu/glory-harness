//! [V98] Pruebas de Plan Mode revisable, rewind y aprobación granular del
//! modo web (`24CA-1` C2): fixture + endpoints reales.

use super::*;
use axum::{
    body::Body,
    http::{header, Method, Request, StatusCode},
};
use glory_harness_core::aprobacion::{PeticionAprobacion, RespuestaAprobacion};
use glory_harness_core::permiso::Permiso;
use glory_harness_core::ports::MensajePersistido;
use glory_harness_core::PersistenciaTurnos;
use tower::ServiceExt;

/// Petición autenticada con la cookie firmada de la sesión.
pub(super) fn pedir(
    state: &Arc<AppState>,
    sid: &str,
    metodo: Method,
    ruta: &str,
    cuerpo: Option<Value>,
) -> Request<Body> {
    let b = Request::builder()
        .method(metodo)
        .uri(format!("/api/v1/session/{sid}{ruta}"))
        .header(
            header::COOKIE,
            format!("{}={}", COOKIE_SESION, state.secreto.empaquetar(sid)),
        );
    match cuerpo {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .unwrap(),
        None => b.body(Body::empty()).unwrap(),
    }
}

pub(super) async fn responder(state: &Arc<AppState>, req: Request<Body>) -> (StatusCode, Value) {
    let app = router(Arc::clone(state));
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 256 * 1024).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Espera el `turn.finished` de la difusión SSE y devuelve los tipos de
/// `agent.event` vistos antes (para comprobar el `plan_propuesto`).
async fn correr_turno_fixture(
    state: &Arc<AppState>,
    sesion: &Arc<SesionWeb>,
    sid: &str,
    mensaje: &str,
) -> Vec<String> {
    let mut rx = sesion.sse.lock().await.suscribir().1;
    let (status, _) = responder(
        state,
        pedir(state, sid, Method::POST, "/turns", Some(serde_json::json!({ "message": mensaje }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut tipos = Vec::new();
    loop {
        let en_cable = tokio::time::timeout(std::time::Duration::from_secs(10), rx.recv())
            .await
            .expect("eventos a tiempo")
            .expect("canal abierto");
        let v: Value = serde_json::from_str(&en_cable).expect("cable json");
        if v["event"] == "agent.event" {
            tipos.push(v["data"]["tipo"].as_str().unwrap_or("").to_string());
        }
        if v["event"] == "turn.finished" {
            return tipos;
        }
    }
}

#[tokio::test]
async fn plan_fixture_se_revisa_edita_aplica_y_deshace() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let tipos = correr_turno_fixture(&state, &sesion, &sid, "haz un plan").await;
    assert!(tipos.iter().any(|t| t == "plan_propuesto"), "emite plan_propuesto: {tipos:?}");

    let (status, plan) = responder(&state, pedir(&state, &sid, Method::GET, "/plan", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(plan["aplicado"], false);
    assert_eq!(plan["cambios"].as_array().map(Vec::len), Some(2));
    assert_eq!(plan["cambios"][0]["ruta"], "desktop/app/src/ejemplo.ts");

    // Editar el segundo cambio: el diff se recalcula contra el estado real.
    let (status, editado) = responder(
        &state,
        pedir(
            &state,
            &sid,
            Method::POST,
            "/plan",
            Some(serde_json::json!({
                "accion": "editar",
                "ruta": "docs/plan-ejemplo.md",
                "contenido": "# Otro plan\n"
            })),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(editado["cambios"][1]["despues"], "# Otro plan\n");

    let (status, aplicado) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/plan", Some(serde_json::json!({ "accion": "aplicar" }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(aplicado["aplicado"], true);
    assert!(aplicado["resultado"].as_str().unwrap_or("").contains("Propuesta aplicada"));
    let base = std::env::temp_dir().join("glory-harness-plan-fixture");
    let escrito = std::fs::read_to_string(base.join("desktop/app/src/ejemplo.ts")).unwrap_or_default();
    assert!(escrito.contains("export const plan = true;"), "archivo aplicado: {escrito:?}");

    // Deshacer restaura el checkpoint y reabre la propuesta.
    let (status, deshecho) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/plan", Some(serde_json::json!({ "accion": "deshacer" }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(deshecho["aplicado"], false);
    assert!(!base.join("desktop/app/src/ejemplo.ts").exists(), "checkpoint restaurado");

    let (status, descartado) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/plan", Some(serde_json::json!({ "accion": "descartar" }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(descartado["cambios"].as_array().map(Vec::len), Some(0));
}

#[tokio::test]
async fn plan_sin_propuesta_responde_vacio_y_accion_falla() {
    let state = state_test();
    let (sid, _) = sesion_memoria(&state).await;
    let (status, plan) = responder(&state, pedir(&state, &sid, Method::GET, "/plan", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(plan["cambios"].as_array().map(Vec::len), Some(0));
    let (status, cuerpo) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/plan", Some(serde_json::json!({ "accion": "aplicar" }))),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(cuerpo["code"], "sin_plan");
}

#[tokio::test]
async fn rewind_web_poda_el_tramo_posterior() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let (comun, conv) = {
        let g = sesion.comun.lock().await;
        (g.clone(), sesion.conversacion_id.lock().await.expect("conv"))
    };
    let u1 = Uuid::new_v4();
    let a1 = Uuid::new_v4();
    let u2 = Uuid::new_v4();
    let ahora = chrono::Utc::now();
    for (id, rol, contenido, delta) in [
        (u1, "user", "primero", 3i64),
        (a1, "assistant", "respuesta", 2),
        (u2, "user", "segundo", 1),
    ] {
        comun
            .persistencia
            .guardar_mensaje(&MensajePersistido {
                id,
                conversacion_id: conv,
                rol: rol.into(),
                contenido: contenido.into(),
                creado_en: ahora - chrono::Duration::seconds(delta),
            })
            .await
            .expect("guardar mensaje");
    }
    let ruta = format!("/conversations/{conv}/rewind");
    let (status, carga) = responder(
        &state,
        pedir(&state, &sid, Method::POST, &ruta, Some(serde_json::json!({ "hasta_mensaje_id": u2, "editar": true }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mensajes = carga["mensajes"].as_array().expect("mensajes");
    assert_eq!(mensajes.len(), 2, "editar borra el objetivo (u2) y conserva u1 + a1");
    assert_eq!(carga["archivos_tramo"].as_array().map(Vec::len), Some(0));

    let (status, carga) = responder(
        &state,
        pedir(&state, &sid, Method::POST, &ruta, Some(serde_json::json!({ "hasta_mensaje_id": u1, "editar": false }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(carga["mensajes"].as_array().map(Vec::len), Some(1), "sin editar conserva el objetivo");
    let restantes = comun.persistencia.listar_mensajes(conv).await.expect("listar");
    assert_eq!(restantes.len(), 1);
}

#[tokio::test]
async fn aprobacion_web_sesion_siempre_y_nota() {
    let state = state_test();
    let (sid, sesion) = sesion_memoria(&state).await;
    let (runtime, persistencia) = {
        let g = sesion.comun.lock().await;
        (Arc::clone(&g.runtime), Arc::clone(&g.persistencia))
    };
    runtime.registry.fijar_espera_aprobacion_en_turno(true);

    // "Esta sesión": regla Allow en el registro, sin persistir.
    let rx1 = runtime
        .registry
        .registrar_peticion(PeticionAprobacion::nueva(
            "ap-1",
            "comando",
            serde_json::json!({ "comando": "git status" }),
            "comando:alto",
        ))
        .expect("canal de espera");
    let (status, cuerpo) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/approvals/ap-1", Some(serde_json::json!({ "approved": true, "sesion": true }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cuerpo["ok"], true);
    assert_eq!(rx1.await.expect("respuesta"), RespuestaAprobacion::Sesion);
    assert!(crate::servicio::reglas_permiso::leer_reglas(&persistencia).is_empty());
    let reglas_sesion = runtime.registry.reglas();
    assert_eq!(reglas_sesion.last().map(|r| r.categoria.as_str()), Some("comando:seguro"));
    assert_eq!(reglas_sesion.last().map(|r| r.accion), Some(Permiso::Allow));

    // "Siempre": persiste la regla Allow de la clase en config.
    let rx2 = runtime
        .registry
        .registrar_peticion(PeticionAprobacion::nueva(
            "ap-2",
            "comando",
            serde_json::json!({ "comando": "git log" }),
            "comando:alto",
        ))
        .expect("canal de espera");
    let (status, _) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/approvals/ap-2", Some(serde_json::json!({ "approved": true, "siempre": true }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rx2.await.expect("respuesta"), RespuestaAprobacion::Siempre);
    let reglas = crate::servicio::reglas_permiso::leer_reglas(&persistencia);
    assert_eq!(reglas.len(), 1);
    assert_eq!(reglas[0].categoria, "comando:seguro");
    assert_eq!(reglas[0].patron, "**");
    assert_eq!(reglas[0].accion, Permiso::Allow);

    // Rechazar con nota: la nota llega al turno en espera.
    let rx3 = runtime
        .registry
        .registrar_peticion(PeticionAprobacion::nueva(
            "ap-3",
            "file_write",
            serde_json::json!({ "ruta": "src/a.rs" }),
            "escritura:src/a.rs",
        ))
        .expect("canal de espera");
    let (status, _) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/approvals/ap-3", Some(serde_json::json!({ "approved": false, "nota": "  usa otro archivo  " }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        rx3.await.expect("respuesta"),
        RespuestaAprobacion::RechazarConNota("usa otro archivo".into())
    );

    // Duplicada: ya no hay petición pendiente.
    let (status, cuerpo) = responder(
        &state,
        pedir(&state, &sid, Method::POST, "/approvals/ap-3", Some(serde_json::json!({ "approved": true }))),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cuerpo["duplicada"], true);
}
