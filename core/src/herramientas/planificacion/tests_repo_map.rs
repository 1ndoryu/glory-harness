use super::*;
use std::sync::Arc;

fn dir_aislada(nombre: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gh-map-{}-{}-{nombre}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("crear dir temporal");
    dir
}

fn sandbox_con_fixture() -> (Arc<SandboxArchivos>, std::path::PathBuf) {
    let dir = dir_aislada("f7");
    std::fs::write(dir.join("main.rs"), "fn main() {\n}\nstruct App;\n").expect("seed");
    std::fs::write(
        dir.join("app.ts"),
        "export class Tienda {\n}\nexport function comprar() {}\n",
    )
    .expect("seed");
    std::fs::write(dir.join("notas.md"), "# título\n").expect("seed");
    std::fs::create_dir_all(dir.join("node_modules")).expect("seed");
    std::fs::write(dir.join("node_modules").join("lib.js"), "function x() {}").expect("seed");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    (sandbox, dir)
}

#[test]
fn extrae_simbolos_rust_ts_y_omite_no_codigo() {
    let (sandbox, dir) = sandbox_con_fixture();
    let mapa = construir_mapa(&sandbox, ".", "", None).expect("mapa");
    let lineas: Vec<String> = mapa
        .simbolos
        .iter()
        .map(|p| format!("{}:{} {}", p.simbolo.ruta, p.simbolo.tipo, p.simbolo.nombre))
        .collect();
    assert!(
        lineas.contains(&"main.rs:fn main".to_string()),
        "{lineas:?}"
    );
    assert!(
        lineas.contains(&"main.rs:struct App".to_string()),
        "{lineas:?}"
    );
    assert!(
        lineas.contains(&"app.ts:class Tienda".to_string()),
        "{lineas:?}"
    );
    assert!(
        lineas.contains(&"app.ts:function comprar".to_string()),
        "{lineas:?}"
    );
    assert!(
        !lineas.iter().any(|l| l.contains("notas.md")),
        "md no se indexa"
    );
    assert!(
        !lineas.iter().any(|l| l.contains("node_modules")),
        "deps no se indexan"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn la_consulta_ordena_nombre_sobre_solo_ruta() {
    let (sandbox, dir) = sandbox_con_fixture();
    /* `otra` solo coincide por ruta (tiendax/); `Tienda` por nombre. */
    std::fs::create_dir_all(dir.join("tiendax")).expect("seed");
    std::fs::write(
        dir.join("tiendax").join("otro.py"),
        "def otra():\n    pass\n",
    )
    .expect("seed");
    let mapa = construir_mapa(&sandbox, ".", "tienda", None).expect("mapa");
    let nombres: Vec<&str> = mapa
        .simbolos
        .iter()
        .map(|p| p.simbolo.nombre.as_str())
        .collect();
    let pos_tienda = nombres
        .iter()
        .position(|n| *n == "Tienda")
        .expect("Tienda indexada");
    let pos_otra = nombres
        .iter()
        .position(|n| *n == "otra")
        .expect("otra indexada");
    assert!(
        pos_tienda < pos_otra,
        "el nombre gana a la sola ruta: {nombres:?}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn el_limite_acota_con_aviso_en_render() {
    let (sandbox, dir) = sandbox_con_fixture();
    let mapa = construir_mapa(&sandbox, ".", "", Some(2)).expect("mapa");
    assert_eq!(mapa.simbolos.len(), 2);
    assert!(mapa.total_simbolos > 2);
    let texto = render_mapa(&mapa);
    assert!(texto.contains("[truncado:"), "avisa del corte por límite");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn el_alcance_fuera_del_workspace_falla() {
    let (sandbox, dir) = sandbox_con_fixture();
    let err = construir_mapa(&sandbox, "../fuera", "", None).expect_err("escape");
    assert!(!err.to_string().is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn ignora_vault_secretos_y_archivos_grandes() {
    let dir = dir_aislada("f7-secretos");
    std::fs::write(dir.join(".env"), "CLAVE=secreta\n").expect("seed");
    std::fs::write(dir.join("grande.rs"), "fn g() {}\n").expect("seed");
    std::fs::write(dir.join("pesado.rs"), "fn pesado() {}\n".repeat(20_000)).expect("seed");
    let vault = dir.join(".glory-harness").join("backups").join("x");
    std::fs::create_dir_all(&vault).expect("seed");
    std::fs::write(vault.join("oculto.rs"), "fn oculto() {}\n").expect("seed");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    assert!(sandbox.es_secreto(".env"), "precondición: .env es secreto");
    assert!(
        sandbox.es_secreto(".glory-harness/backups/x/oculto.rs"),
        "precondición: el vault es zona bloqueada"
    );
    let mapa = construir_mapa(&sandbox, ".", "", None).expect("mapa");
    assert!(
        !mapa.simbolos.iter().any(|p| p.simbolo.ruta == ".env"),
        "secretos fuera del mapa"
    );
    assert!(
        !mapa.simbolos.iter().any(|p| p.simbolo.nombre == "oculto"),
        "el vault nunca se indexa"
    );
    assert!(mapa.simbolos.iter().any(|p| p.simbolo.nombre == "g"));
    assert!(
        !mapa.simbolos.iter().any(|p| p.simbolo.nombre == "pesado"),
        "archivos >200 KB se saltan"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn impl_rust_apunta_al_tipo_y_mod_se_indexa() {
    assert_eq!(
        simbolo_rust("impl VaultArchivos {"),
        Some(("impl", "VaultArchivos".to_string()))
    );
    assert_eq!(
        simbolo_rust("impl Display for Salida {"),
        Some(("impl", "Salida".to_string()))
    );
    assert_eq!(
        simbolo_rust("pub(crate) fn leer(&self) {"),
        Some(("fn", "leer".to_string()))
    );
    assert_eq!(simbolo_rust("use std::fs;"), None, "imports fuera");
    assert_eq!(simbolo_rust("    // comentario"), None, "comentarios fuera");
    assert_eq!(
        simbolo_ts("export default function principal() {"),
        Some(("function", "principal".to_string()))
    );
    assert_eq!(
        simbolo_py("async def turno():"),
        Some(("def", "turno".to_string()))
    );
}

#[tokio::test]
async fn tool_ok_con_resumen_y_fail_closed_sin_sandbox() {
    let (sandbox, dir) = sandbox_con_fixture();
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = AgentToolContext {
        ambito_memoria: crate::ports::AmbitoMemoria::Global,
        user_id: uuid::Uuid::new_v4(),
        persistencia: &persistencia,
        web_fetch: None,
        web_search: None,
        ai_provider: None,
        sandbox_archivos: Some(sandbox),
        dominio: None,
        todo: None,
        plan: None,
        navegador: None,
        conversacion_id: uuid::Uuid::nil(),
        tx_eventos: None,
    };
    let resultado = ToolRepoMap
        .ejecutar(&ctx, json!({"consulta": "tienda"}))
        .await
        .expect("tool responde");
    assert!(resultado.contenido.contains("mapa del repo"));
    assert!(resultado.contenido.contains("Tienda"));
    assert!(resultado.resumen.contains("símbolos"));
    /* Sin sandbox: error claro, nunca falso éxito. */
    let ctx_sin = AgentToolContext {
        sandbox_archivos: None,
        ..ctx
    };
    let err = ToolRepoMap
        .ejecutar(&ctx_sin, json!({}))
        .await
        .expect_err("sin sandbox debe fallar");
    assert!(err.to_string().contains("modo local"));
    std::fs::remove_dir_all(&dir).ok();
}
