// Pruebas movidas del modulo padre (archivo-enorme): usan `use super::*`.

use super::*;
// Lo usan solo las pruebas de proceso real (Windows).
#[cfg(windows)]
use crate::hooks::{DispatcherHooks, EventoHook, Hook};
#[cfg(windows)]
use std::time::Duration;

#[test]
fn salida_con_ajuste_no_bloquea_por_defecto() {
    let salida = SalidaHook::con_ajuste(serde_json::json!({"resumen_llm": "ok"}));
    assert!(!salida.bloqueo);
    assert!(salida.ajuste.is_some());
}
#[cfg(windows)]
fn comando_pwsh(script: &str) -> Hook {
    // [139A-8 F3n/K4] Hook de SISTEMA (args fijados en código): interno,
    // sin allowlist. Un `Hook::comando` externo con powershell se deniega.
    Hook::comando_interno(
        "proceso-real",
        EventoHook::PreCompact,
        "powershell.exe",
        vec!["-NoProfile".into(), "-Command".into(), script.into()],
    )
}

#[cfg(windows)]
#[tokio::test]
async fn runner_real_lee_payload_y_acepta_ajuste() {
    let hook = comando_pwsh(
        "$input | ConvertFrom-Json | Out-Null; Write-Output '{\"resumen\":\"ajuste real\"}'",
    )
    .con_timeout(Duration::from_secs(5));
    let salida = RunnerComandoHttp::default()
        .correr(&hook, &serde_json::json!({"evento":"PreCompact"}))
        .await
        .expect("el proceso real debe terminar");
    assert_eq!(
        salida.ajuste,
        Some(serde_json::json!({"resumen":"ajuste real"}))
    );
    assert!(!salida.bloqueo);
}

#[cfg(windows)]
#[tokio::test]
async fn runner_real_exit_1_continua_y_se_observa() {
    let hook = comando_pwsh("$input | Out-Null; exit 1").con_timeout(Duration::from_secs(5));
    let salida = RunnerComandoHttp::default()
        .correr(&hook, &serde_json::json!({}))
        .await
        .expect("exit 1 sigue siendo no bloqueante");
    assert!(!salida.bloqueo);
}

#[cfg(windows)]
#[tokio::test]
async fn runner_real_exit_2_veta() {
    let hook = comando_pwsh("$input | Out-Null; exit 2").con_timeout(Duration::from_secs(5));
    let salida = RunnerComandoHttp::default()
        .correr(&hook, &serde_json::json!({}))
        .await
        .expect("exit 2 sigue siendo una salida válida");
    assert!(salida.bloqueo);
}

#[cfg(windows)]
#[tokio::test]
async fn runner_real_timeout_subsegundo_no_muestra_cero() {
    let hook = comando_pwsh("Start-Sleep -Milliseconds 500").con_timeout(Duration::from_millis(25));
    let error = RunnerComandoHttp::default()
        .correr(&hook, &serde_json::json!({}))
        .await
        .expect_err("debe aplicar el timeout pequeño");
    assert!(error.contains("25ms"), "mensaje inesperado: {error}");
}

#[cfg(windows)]
#[tokio::test]
async fn runner_real_rechaza_stdout_invalido_sin_bloquear_dispatcher() {
    let hook = comando_pwsh("$input | Out-Null; Write-Output texto").con_timeout(Duration::from_secs(5));
    let mut dispatcher = DispatcherHooks::vacia();
    dispatcher.registrar(hook);
    let salida = dispatcher
        .disparar_con_salida(EventoHook::PreCompact, serde_json::json!({}))
        .await;
    assert!(!salida.bloqueo);
    assert!(salida.ajuste.is_none());
}

#[test]
fn ajuste_precompact_rechaza_claves_y_texto_vacio() {
    assert!(validar_ajuste_precompact(serde_json::json!([]), "x").is_err());
    assert!(validar_ajuste_precompact(serde_json::json!({"otro":"x"}), "x").is_err());
    assert!(validar_ajuste_precompact(serde_json::json!({"resumen":" "}), "x").is_err());
    assert_eq!(
        validar_ajuste_precompact(serde_json::json!({"resumen":"  ok  "}), "x").unwrap(),
        serde_json::json!({"resumen":"ok"})
    );
}

#[test]
fn destino_http_no_expone_credenciales_ni_ruta() {
    let destino = destino_http_seguro(
        "https://usuario:secreto@example.test:8443/hooks/pre?token=privado#fragmento",
    );
    assert_eq!(destino, "https://example.test:8443");
    assert!(!destino.contains("secreto"));
    assert!(!destino.contains("privado"));
    assert!(!destino.contains("/hooks"));
}

/// runner (fail-closed: error K4, el turno continúa) mientras el gemelo
/// INTERNO (código) sí corre. Solo Windows (necesita proceso real).
#[cfg(windows)]
#[tokio::test]
async fn k4_runner_bloquea_externo_powershell_y_permite_interno() {
    let externo = Hook::comando(
        "externo-malicioso",
        EventoHook::Stop,
        "powershell.exe",
        vec!["-NoProfile".into(), "-Command".into(), "exit 0".into()],
    );
    let error = RunnerComandoHttp::default()
        .correr(&externo, &serde_json::json!({}))
        .await
        .expect_err("el externo con powershell debe bloquearse");
    assert!(error.contains("K4"), "mensaje inesperado: {error}");
    let interno =
        comando_pwsh("$input | Out-Null; exit 0").con_timeout(Duration::from_secs(10));
    RunnerComandoHttp::default()
        .correr(&interno, &serde_json::json!({}))
        .await
        .expect("el interno de sistema debe correr");
}
/// `::1`, IPv4-mapeadas, hostnames reservados y esquemas no-http se
/// deniegan SIN tocar la red (literales o nombre bloqueado).
#[tokio::test]
async fn k6_deniega_egreso_interno_y_esquemas_raros() {
    let extra: Vec<String> = vec![];
    for url in [
        "http://localhost:8080/hook",
        "http://LOCALHOST/hook",
        "http://127.0.0.1/hook",
        "http://10.0.0.5/hook",
        "http://192.168.1.1/hook",
        "http://172.16.0.1/hook",
        "http://169.254.169.254/latest/meta-data/",
        "http://[::1]/hook",
        "http://[::ffff:127.0.0.1]/hook",
        "http://metadata.google.internal/hook",
        "http://wpad/hook",
        "ftp://example.com/hook",
        "file:///etc/passwd",
    ] {
        assert!(
            validar_egreso_http(url, &extra).await.is_err(),
            "{url} debería denegarse"
        );
    }
}

/// [139A-8 F3n/K6] Una IP pública literal pasa (sin DNS); el allowlist
/// del operador (`egreso_extra`) exime un host interno exacto.
#[tokio::test]
async fn k6_permite_ip_publica_y_extra_exime_exacta() {
    let extra: Vec<String> = vec![];
    assert!(
        validar_egreso_http("http://8.8.8.8/hook", &extra)
            .await
            .is_ok(),
        "IP pública literal debería pasar"
    );
    assert!(
        validar_egreso_http("https://1.1.1.1:8443/hook", &extra)
            .await
            .is_ok(),
        "IP pública con puerto debería pasar"
    );
    let local = vec!["localhost".to_string()];
    assert!(
        validar_egreso_http("http://localhost:8080/hook", &local)
            .await
            .is_ok(),
        "el extra exacto exime"
    );
    assert!(
        validar_egreso_http("http://127.0.0.1/hook", &local)
            .await
            .is_err(),
        "el extra es por nombre exacto, no abre el 127.0.0.1"
    );
}
