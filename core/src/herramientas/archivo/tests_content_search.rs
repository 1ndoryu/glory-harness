use super::*;
use std::sync::Arc;

fn dir_aislada(nombre: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gh-cs-{}-{}-{nombre}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("crear dir temporal");
    dir
}

fn ctx_con_sandbox(
    sandbox: Arc<SandboxArchivos>,
    persistencia: &crate::contrato_tests::PersistenciaMock,
) -> AgentToolContext<'_> {
    AgentToolContext {
        ambito_memoria: crate::ports::AmbitoMemoria::Global,
        user_id: uuid::Uuid::new_v4(),
        persistencia,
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
    }
}

/// Limpia workspace e índice para no acumular temp entre corridas.
fn limpiar(dir: &Path, sandbox: &SandboxArchivos) {
    let base = base_canonica(sandbox);
    std::fs::remove_dir_all(dir_indice_para(&base)).ok();
    std::fs::remove_dir_all(dir).ok();
}

#[tokio::test]
async fn encuentra_texto_con_indice_integrado() {
    let dir = dir_aislada("integrado");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("a.rs", "fn registrar_tools_archivo() {}\n// nada\n")
        .expect("seed a.rs");
    sandbox
        .escribir("b.txt", "registrar_tools_archivo aparece aquí\n")
        .expect("seed b.txt");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "registrar_tools_archivo"}))
        .await
        .expect("el motor integrado responde");
    assert!(
        resultado.contenido.contains("a.rs:1:"),
        "coincidencia con línea: {}",
        resultado.contenido
    );
    assert!(resultado.contenido.contains("b.txt:1:"));
    assert!(
        resultado.resumen.contains("[motor: tgrep integrado"),
        "el resumen declara el motor: {}",
        resultado.resumen
    );
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}

#[tokio::test]
async fn respeta_glob_y_solo_archivos() {
    let dir = dir_aislada("glob");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("main.rs", "llamada centinela_uno()\n")
        .expect("seed rs");
    sandbox
        .escribir("nota.md", "centinela_uno también aquí\n")
        .expect("seed md");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolContentSearch
        .ejecutar(
            &ctx,
            json!({"patron": "centinela_uno", "glob": "*.rs", "solo_archivos": true}),
        )
        .await
        .expect("búsqueda con glob");
    assert_eq!(resultado.contenido.trim(), "main.rs");
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}

#[tokio::test]
async fn ve_contenido_escrito_despues_del_primer_indice() {
    let dir = dir_aislada("frescura");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("viejo.rs", "contenido inicial sin marca\n")
        .expect("seed");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let primero = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "marca_fresca"}))
        .await
        .expect("primera búsqueda");
    assert!(primero.contenido.contains("Sin resultados"));

    /* Escritura posterior a través del sandbox (misma sesión del
     * agente): la siguiente búsqueda debe verla (rebuild por foto). */
    let sandbox_escritor = ctx.sandbox_archivos.as_ref().expect("sandbox en contexto");
    sandbox_escritor
        .escribir("nuevo.rs", "aquí está la marca_fresca\n")
        .expect("escritura posterior");
    let segundo = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "marca_fresca"}))
        .await
        .expect("segunda búsqueda");
    assert!(
        segundo.contenido.contains("nuevo.rs:1:"),
        "ve la escritura posterior: {}",
        segundo.contenido
    );
    assert!(
        segundo.resumen.contains("índice reconstruido"),
        "el resumen avisa del rebuild: {}",
        segundo.resumen
    );
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}

#[tokio::test]
async fn patron_vacio_e_invalido_fallan_cerrado() {
    let dir = dir_aislada("args");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "   "}))
        .await
        .expect_err("patrón vacío → error");
    assert!(error.to_string().contains("vacío"));
    let error = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "("}))
        .await
        .expect_err("sintaxis inválida → error");
    assert!(error.to_string().contains("inválido"));
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}

#[tokio::test]
async fn ignora_binarios_y_secretos() {
    let dir = dir_aislada("binsec");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    let mut binario = b"cabecera marca_oculta".to_vec();
    binario.push(0);
    binario.extend_from_slice(b"cola marca_oculta");
    std::fs::write(dir.join("a.bin"), binario).expect("seed binario");
    /* `.env` está en la lista negra de secretos: `escribir` lo
     * rechaza, así que se siembra por filesystem para probar que la
     * lectura de verificación lo excluye aunque esté indexado. */
    std::fs::write(dir.join(".env"), "marca_oculta=secreto\n").expect("seed secreto");
    sandbox
        .escribir("ok.txt", "aquí sí hay marca_oculta\n")
        .expect("seed texto");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "marca_oculta"}))
        .await
        .expect("búsqueda");
    assert!(
        !resultado.contenido.contains("a.bin"),
        "el binario no aparece: {}",
        resultado.contenido
    );
    assert!(
        !resultado.contenido.contains(".env"),
        "el secreto no aflora: {}",
        resultado.contenido
    );
    assert!(resultado.contenido.contains("ok.txt:1:"));
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}

#[tokio::test]
async fn alternancia_regex_funciona() {
    let dir = dir_aislada("alternancia");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("t.rs", "// alfa: uno\n// beta: dos\n// nada\n")
        .expect("seed");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolContentSearch
        .ejecutar(&ctx, json!({"patron": "alfa|beta"}))
        .await
        .expect("alternancia");
    assert!(resultado.contenido.contains("t.rs:1:"));
    assert!(resultado.contenido.contains("t.rs:2:"));
    assert!(!resultado.contenido.contains("t.rs:3:"));
    let sandbox2 = SandboxArchivos::nuevo(&dir).expect("sandbox");
    limpiar(&dir, &sandbox2);
}
