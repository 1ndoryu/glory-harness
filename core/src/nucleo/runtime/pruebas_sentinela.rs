//! [V28] Pruebas deterministas de la integración opt-in de `sentinela-core`:
//! bloqueo `PreToolUse` de `comando`, análisis `PostToolUse` de `file_write`/
//! `file_patch` y aviso opcional `Pre-Done`.

use std::path::PathBuf;
use std::sync::Arc;

use uuid::Uuid;

use super::construccion::{PuertosHarness, TurnoConfig};
use super::turno::EstadoTurno;
use super::AgentRuntime;
use crate::evento::AgenteEvento;
use crate::llm::{AiToolCall, LlavesProveedor, LlmProviderService};
use crate::nucleo::memoria::soporte::TiendaPrueba;
use crate::sandbox::SandboxArchivos;
use crate::sentinela::SentinelaConfig;
use crate::tool::AgentToolRegistry;

fn dir_temporal(nombre: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "gh-v28-{}-{}-{nombre}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ))
}

fn runtime_con_sentinela(workspace: &std::path::Path, sentinela: SentinelaConfig) -> AgentRuntime {
    let sandbox = Arc::new(
        SandboxArchivos::nuevo(workspace.to_str().expect("ruta utf8")).expect("sandbox"),
    );
    let mut registry = AgentToolRegistry::new();
    crate::tools_archivo::registrar_tools_archivo(&mut registry, Some(sandbox), true);
    AgentRuntime::nuevo(
        registry,
        PuertosHarness {
            persistencia: Arc::new(TiendaPrueba::default()),
            llm: Arc::new(LlmProviderService::new(LlavesProveedor::from_env())),
            web_search: None,
            web_fetch: None,
            dominio: None,
            ejecutor_comando: None,
            programador_tareas: None,
            navegador: None,
        },
        TurnoConfig {
            workspace: Some(workspace.to_string_lossy().into_owned()),
            sentinela,
            ..TurnoConfig::default()
        },
    )
}

#[tokio::test]
async fn v28_sentinela_bloquea_comando_antes_de_ejecutar() {
    let dir = dir_temporal("sentinela-cmd");
    std::fs::create_dir_all(&dir).expect("tmp");
    let runtime = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            ..Default::default()
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::channel(8);
    let call = AiToolCall {
        id: "1".into(),
        nombre: "comando".into(),
        argumentos: serde_json::json!({"comando": "git reset --hard HEAD~1"}),
    };
    let res = runtime
        .ejecutar_tool(Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), &call, &tx)
        .await
        .expect("resultado");
    assert!(!res.ok);
    assert_eq!(res.resumen, "bloqueado_por_sentinela");
    assert!(res.contenido.contains("BLOQUEADO POR SENTINELA"));
    assert!(res.contenido.contains("Sugerencia:"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn v28_sentinela_analiza_file_write_y_file_patch() {
    let dir = dir_temporal("sentinela-write");
    std::fs::create_dir_all(dir.join("src")).expect("tmp");
    let runtime = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            ..Default::default()
        },
    );
    let (tx, _rx) = tokio::sync::mpsc::channel(8);
    let call = AiToolCall {
        id: "1".into(),
        nombre: "file_write".into(),
        argumentos: serde_json::json!({
            "ruta": "src/a.rs",
            "contenido": "pub fn f() { let x = 1; x.unwrap(); }\n// TODO: validar\n"
        }),
    };
    let res = runtime
        .ejecutar_tool(Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), &call, &tx)
        .await
        .expect("resultado");
    assert!(res.ok);
    assert!(
        res.contenido.contains("[sentinela] Hallazgos en 'src/a.rs'"),
        "{}",
        res.contenido
    );
    assert!(res.contenido.contains("panico-en-produccion-rs"), "{}", res.contenido);

    std::fs::write(dir.join("src/b.rs"), "pub fn g() { let y = 2; y }\n").expect("write");
    let patch = AiToolCall {
        id: "2".into(),
        nombre: "file_patch".into(),
        argumentos: serde_json::json!({
            "ruta": "src/b.rs",
            "buscar": "y }",
            "reemplazar": "y.unwrap() }"
        }),
    };
    let res = runtime
        .ejecutar_tool(Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), &patch, &tx)
        .await
        .expect("resultado");
    assert!(res.ok);
    assert!(
        res.contenido.contains("[sentinela] Hallazgos en 'src/b.rs'"),
        "{}",
        res.contenido
    );
    assert!(res.contenido.contains("panico-en-produccion-rs"), "{}", res.contenido);

    let off = runtime_con_sentinela(&dir, SentinelaConfig::default());
    let call_off = AiToolCall {
        id: "3".into(),
        nombre: "file_write".into(),
        argumentos: serde_json::json!({
            "ruta": "src/c.rs",
            "contenido": "pub fn h() { let z = 3; z.unwrap(); }\n"
        }),
    };
    let res = off
        .ejecutar_tool(Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), &call_off, &tx)
        .await
        .expect("resultado");
    assert!(res.ok);
    assert!(!res.contenido.contains("[sentinela]"), "{}", res.contenido);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn v28_sentinela_pre_done_es_opcional_y_anexa_aviso() {
    let dir = dir_temporal("sentinela-predone");
    std::fs::create_dir_all(&dir).expect("tmp");
    let runtime = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            pre_done: true,
            ..Default::default()
        },
    );
    let mut estado = EstadoTurno::nuevo(
        "sistema".into(),
        Vec::new(),
        "hola".into(),
        Uuid::new_v4(),
    );
    estado.archivos_tocados.insert(
        "src/a.rs".into(),
        "pub fn f() { let x = 1; x.unwrap(); }\n".into(),
    );
    estado.respuesta_final = Some("Listo.".into());
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    runtime.aplicar_sentinela_pre_done(&mut estado, &tx).await;
    let final_txt = estado.respuesta_final.clone().expect("respuesta");
    assert!(final_txt.contains("[sentinela Pre-Done]"), "{final_txt}");
    assert!(final_txt.contains("panico-en-produccion-rs"), "{final_txt}");
    match rx.recv().await {
        Some(AgenteEvento::Token { texto }) => {
            assert!(texto.contains("[sentinela Pre-Done]"));
        }
        otro => panic!("se esperaba Token, llegó {otro:?}"),
    }

    let off = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            ..Default::default()
        },
    );
    let mut estado_off = EstadoTurno::nuevo(
        "sistema".into(),
        Vec::new(),
        "hola".into(),
        Uuid::new_v4(),
    );
    estado_off.archivos_tocados.insert(
        "src/a.rs".into(),
        "pub fn f() { let x = 1; x.unwrap(); }\n".into(),
    );
    estado_off.respuesta_final = Some("Listo.".into());
    off.aplicar_sentinela_pre_done(&mut estado_off, &tx).await;
    assert_eq!(estado_off.respuesta_final.as_deref(), Some("Listo."));
    let _ = std::fs::remove_dir_all(&dir);
}

async fn ejecutar(runtime: &AgentRuntime, call: AiToolCall) -> crate::tool::AgentToolResult {
    let (tx, _rx) = tokio::sync::mpsc::channel(8);
    runtime
        .ejecutar_tool(Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4(), &call, &tx)
        .await
        .expect("resultado")
}

fn parche(id: &str, ruta: &str, buscar: &str, reemplazar: &str) -> AiToolCall {
    AiToolCall {
        id: id.into(),
        nombre: "file_patch".into(),
        argumentos: serde_json::json!({"ruta": ruta, "buscar": buscar, "reemplazar": reemplazar}),
    }
}

#[tokio::test]
async fn v64_sentinela_filtra_lineas_tocadas_deduplica_y_telemetria() {
    let dir = dir_temporal("sentinela-v64");
    std::fs::create_dir_all(dir.join("src")).expect("tmp");
    let runtime = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            ..Default::default()
        },
    );
    // Deuda heredada en la línea 1; el parche solo toca la línea 3.
    std::fs::write(
        dir.join("src/legado.rs"),
        "// TODO: deuda heredada\npub fn a() -> i32 { 1 }\npub fn b() -> i32 { 2 }\n",
    )
    .expect("write");
    let res = ejecutar(
        &runtime,
        parche("1", "src/legado.rs", "pub fn b() -> i32 { 2 }", "pub fn b() -> i32 { (2).unwrap() }"),
    )
    .await;
    assert!(res.ok);
    assert!(res.contenido.contains("[sentinela] Hallazgos en 'src/legado.rs'"), "{}", res.contenido);
    assert!(res.contenido.contains("panico-en-produccion-rs"), "{}", res.contenido);
    assert!(
        !res.contenido.contains("codigo-incompleto"),
        "deuda heredada fuera de las líneas tocadas: {}",
        res.contenido
    );
    {
        let t = runtime.telemetria();
        assert_eq!((t.sentinela_hallazgos, t.sentinela_resueltos, t.sentinela_bloqueos), (1, 0, 0));
    }
    // Otra edición en la misma línea con el mismo hallazgo: no se repite el aviso.
    let res = ejecutar(
        &runtime,
        parche("2", "src/legado.rs", "(2).unwrap()", "(3).unwrap()"),
    )
    .await;
    assert!(res.ok);
    assert!(!res.contenido.contains("[sentinela]"), "aviso duplicado en el turno: {}", res.contenido);
    {
        let t = runtime.telemetria();
        assert_eq!((t.sentinela_hallazgos, t.sentinela_resueltos), (1, 0));
    }
    // Se corrige el hallazgo: cuenta como resuelto y no se anexa aviso.
    let res = ejecutar(&runtime, parche("3", "src/legado.rs", "(3).unwrap()", "3")).await;
    assert!(res.ok);
    assert!(!res.contenido.contains("[sentinela]"), "{}", res.contenido);
    {
        let t = runtime.telemetria();
        assert_eq!((t.sentinela_hallazgos, t.sentinela_resueltos), (1, 1));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn v64_sentinela_muerde_en_python_y_ancla_el_except_silenciado() {
    let dir = dir_temporal("sentinela-v64-py");
    std::fs::create_dir_all(dir.join("scripts")).expect("tmp");
    let runtime = runtime_con_sentinela(
        &dir,
        SentinelaConfig {
            habilitada: true,
            ..Default::default()
        },
    );
    let escribir = |id: &str, cuerpo: &str| AiToolCall {
        id: id.into(),
        nombre: "file_write".into(),
        argumentos: serde_json::json!({"ruta": "scripts/tarea.py", "contenido": cuerpo}),
    };
    let inicial = "def cargar():\n    try:\n        leer()\n    except Exception:\n        pass\n";
    let res = ejecutar(&runtime, escribir("1", inicial)).await;
    assert!(res.ok);
    assert!(res.contenido.contains("[sentinela] Hallazgos en 'scripts/tarea.py'"), "{}", res.contenido);
    assert!(res.contenido.contains("error-silenciado"), "{}", res.contenido);
    // El hallazgo se ancla en el `pass` (línea 5), no en el `except`.
    assert!(res.contenido.contains("scripts/tarea.py:5"), "{}", res.contenido);
    // Reescribir la misma línea con el mismo hallazgo no repite el aviso.
    let res = ejecutar(
        &runtime,
        escribir("2", "def cargar():\n    try:\n        leer()\n    except Exception:\n        pass  # igual\n"),
    )
    .await;
    assert!(res.ok);
    assert!(!res.contenido.contains("[sentinela]"), "aviso duplicado en el turno: {}", res.contenido);
    {
        let t = runtime.telemetria();
        assert_eq!((t.sentinela_hallazgos, t.sentinela_resueltos), (1, 0));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
