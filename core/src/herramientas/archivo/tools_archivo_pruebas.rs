use super::*;

fn registry_con_sandbox() -> (crate::tool::AgentToolRegistry, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("agente-tools-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    let mut registry = crate::tool::AgentToolRegistry::new();
    registrar_tools_archivo(&mut registry, Some(Arc::new(sandbox)), true);
    (registry, dir)
}

#[test]
fn fail_closed_sin_sandbox() {
    let mut registry = crate::tool::AgentToolRegistry::new();
    assert!(!registrar_tools_archivo(&mut registry, None, true));
    assert!(registry.ids().is_empty());
}

#[test]
fn registra_las_tools_con_sandbox() {
    let (registry, _dir) = registry_con_sandbox();
    let ids = registry.ids();
    assert!(ids.contains(&"file_read"));
    assert!(ids.contains(&"file_write"));
    assert!(ids.contains(&"file_patch"));
    assert!(ids.contains(&"file_search"));
    /* [089A-6] content_search viaja con las tools de archivo. */
    assert!(ids.contains(&"content_search"));
    /* [Bloque 3, F7] repo_map viaja con las tools de archivo. */
    assert!(ids.contains(&"repo_map"));
    /* write/patch son efecto; read/search/map no. */
    assert!(registry.tiene_efecto("file_write"));
    assert!(registry.tiene_efecto("file_patch"));
    assert!(!registry.tiene_efecto("file_read"));
    assert!(!registry.tiene_efecto("content_search"));
    assert!(!registry.tiene_efecto("repo_map"));
}

fn dir_aislada(nombre: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gh-f5-{}-{}-{nombre}",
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

fn ctx_con_plan(
    sandbox: Arc<SandboxArchivos>,
    persistencia: &crate::contrato_tests::PersistenciaMock,
    plan: crate::plan::PlanCompartida,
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
        plan: Some(plan),
        navegador: None,
        conversacion_id: uuid::Uuid::nil(),
        tx_eventos: None,
    }
}

/* [318A-16 F5] Modo plan: file_write NO escribe; registra la propuesta
 * en la store del plan y devuelve su diff. El disco queda intacto. */
#[tokio::test]
async fn modo_plan_file_write_registra_propuesta_sin_tocar_disco() {
    let dir = dir_aislada("plan-write");
    std::fs::write(dir.join("doc.txt"), "linea1\n").expect("seed");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let plan = Arc::new(std::sync::RwLock::new(crate::plan::PlanPropuesto::default()));
    let ctx = ctx_con_plan(sandbox.clone(), &persistencia, plan.clone());

    let resultado = ToolFileWrite
        .ejecutar(
            &ctx,
            json!({"ruta": "doc.txt", "contenido": "linea1\nlinea2\n"}),
        )
        .await
        .expect("tool responde");
    assert!(resultado.contenido.contains("PROPUESTA (modo plan)"));
    assert!(resultado.diff.is_some(), "el diff llega al humano");
    /* El disco NO cambió; la propuesta está en la store. */
    let leido = sandbox.leer("doc.txt", 1024).expect("leer");
    assert_eq!(leido.0, "linea1\n", "modo plan nunca escribe");
    assert!(crate::plan::tiene_cambios(&plan));
    let resumen = crate::plan::resumen_plan(&plan);
    assert!(resumen.contains("+linea2"));

    /* Y la aprobación aplica exactamente ese diff (regla de una sola
     * aplicación cubierta en plan::tests). */
    let ok = crate::plan::aplicar_plan(&plan, &sandbox).expect("aplicar");
    assert!(ok.contains("Propuesta aplicada"));
    let aplicado = sandbox.leer("doc.txt", 1024).expect("leer");
    assert_eq!(aplicado.0, "linea1\nlinea2\n");
    std::fs::remove_dir_all(&dir).ok();
}

/* [318A-16 F5] Modo plan: file_patch idem — propuesta, sin escribir. */
#[tokio::test]
async fn modo_plan_file_patch_registra_propuesta_sin_tocar_disco() {
    let dir = dir_aislada("plan-patch");
    std::fs::write(dir.join("doc.txt"), "hola\n").expect("seed");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let plan = Arc::new(std::sync::RwLock::new(crate::plan::PlanPropuesto::default()));
    let ctx = ctx_con_plan(sandbox.clone(), &persistencia, plan.clone());

    let resultado = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "doc.txt", "buscar": "hola", "reemplazar": "adiós"}),
        )
        .await
        .expect("tool responde");
    assert!(resultado.contenido.contains("PROPUESTA (modo plan)"));
    let leido = sandbox.leer("doc.txt", 1024).expect("leer");
    assert_eq!(leido.0, "hola\n", "modo plan nunca aplica el parche");
    assert!(crate::plan::resumen_plan(&plan).contains("-hola"));
    std::fs::remove_dir_all(&dir).ok();
}

/* [318A-15 F5] `file_patch` exige que el fragmento `buscar` exista y sea
 * ÚNICO (paridad opencode `edit`): si no aparece o aparece N veces, falla
 * con mensaje claro en vez de parchear la primera ocurrencia a ciegas. */
#[tokio::test]
async fn file_patch_old_duplicado_falla_con_mensaje_claro() {
    let dir = dir_aislada("patch-duplicado");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("a.txt", "primera x\nsegunda x\n")
        .expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "a.txt", "buscar": "x", "reemplazar": "z"}),
        )
        .await
        .expect_err("'x' aparece 2 veces → debe fallar");
    let mensaje = error.to_string();
    assert!(
        mensaje.contains("2 veces") && mensaje.contains("más específico"),
        "mensaje claro sobre la ambigüedad: {mensaje}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn file_patch_old_ausente_falla_no_encontrado() {
    let dir = dir_aislada("patch-ausente");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("a.txt", "contenido estable\n")
        .expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "a.txt", "buscar": "fantasma", "reemplazar": "z"}),
        )
        .await
        .expect_err("sin ocurrencias → debe fallar");
    let mensaje = error.to_string();
    assert!(
        mensaje.contains("No se encontró") && mensaje.contains("fantasma"),
        "mensaje de no encontrado: {mensaje}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/* [318A-15 F5] E2E con fixture (sin proveedor): secuencia scriptada que
 * replica el flujo real del runtime — el "modelo" crea el plan con `todo`,
 * edita con file_patch y completa el ítem. Aserciones deterministas sobre
 * el resultado que el runtime devuelve al contexto del LLM. */
#[tokio::test]
async fn e2e_fixture_todo_patch_y_cierre_de_plan() {
    let dir = dir_aislada("e2e-todo-patch");
    std::fs::write(dir.join("app.txt"), "hola mundo\n").expect("seed");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    let mut registry = crate::tool::AgentToolRegistry::new();
    assert!(registrar_tools_archivo(
        &mut registry,
        Some(sandbox.clone()),
        true
    ));
    crate::todo::registrar_tool_todo(&mut registry);
    assert!(registry.ids().contains(&"file_patch"));
    assert!(registry.ids().contains(&"todo"));

    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = AgentToolContext {
        ambito_memoria: crate::ports::AmbitoMemoria::Global,
        user_id: uuid::Uuid::new_v4(),
        persistencia: &persistencia,
        web_fetch: None,
        web_search: None,
        ai_provider: None,
        sandbox_archivos: registry.sandbox(),
        dominio: None,
        todo: registry.todo(),
        plan: None,
        navegador: None,
        conversacion_id: uuid::Uuid::nil(),
        tx_eventos: None,
    };

    let plan = registry
        .ejecutar(
            "todo",
            &ctx,
            json!({"accion": "crear", "texto": "Editar el saludo"}),
        )
        .await
        .expect("todo crear");
    assert!(plan.ok && plan.contenido.contains("[ ] Editar el saludo"));

    let parche = registry
        .ejecutar(
            "file_patch",
            &ctx,
            json!({"ruta": "app.txt", "buscar": "hola mundo", "reemplazar": "adiós mundo"}),
        )
        .await
        .expect("file_patch");
    assert!(
        parche.ok && parche.diff.is_some(),
        "el patch devuelve su diff"
    );

    let cierre = registry
        .ejecutar("todo", &ctx, json!({"accion": "completar", "id": 1}))
        .await
        .expect("todo completar");
    assert!(
        cierre.contenido.contains("[x] Editar el saludo"),
        "el plan actualizado vuelve al contexto del modelo: {}",
        cierre.contenido
    );
    let leido = SandboxArchivos::nuevo(&dir)
        .expect("sandbox 2")
        .leer("app.txt", 1024)
        .expect("leer");
    assert_eq!(leido.0, "adiós mundo\n", "la edición quedó aplicada");
    std::fs::remove_dir_all(&dir).ok();
}

// ── [318A-16 F4] file_read por rangos de líneas ────────────────────────

/// Fixture: archivo de `n` líneas "línea k" (1-based).
fn archivo_de_lineas(sandbox: &SandboxArchivos, nombre: &str, n: usize) {
    let contenido = (1..=n)
        .map(|k| format!("línea {k}"))
        .collect::<Vec<_>>()
        .join("\n");
    sandbox
        .escribir(nombre, &contenido)
        .expect("escribir fixture");
}

#[tokio::test]
async fn file_read_rango_valido_devuelve_ventana_con_cabecera() {
    let dir = dir_aislada("f4-rango");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    archivo_de_lineas(&sandbox, "grande.rs", 200);
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolFileRead
        .ejecutar(
            &ctx,
            json!({"ruta": "grande.rs", "offset_linea": 1, "limite_lineas": 40}),
        )
        .await
        .expect("lectura por rango");
    let contenido = resultado.contenido;
    assert!(
        contenido.contains("[lectura de líneas 1-40 de 200 (hay más"),
        "cabecera con rango y total: {contenido}"
    );
    assert!(contenido.contains("línea 1") && contenido.contains("línea 40"));
    assert!(!contenido.contains("línea 41"), "no debe salir la ventana");
    assert!(
        resultado.resumen.contains("líneas 1-40 de 200"),
        "resumen con rango: {}",
        resultado.resumen
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn file_read_rango_medio_sugiere_continuar_desde_el_fin_real() {
    let dir = dir_aislada("f4-rango-medio");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    archivo_de_lineas(&sandbox, "grande.rs", 200);
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolFileRead
        .ejecutar(
            &ctx,
            json!({"ruta": "grande.rs", "offset_linea": 41, "limite_lineas": 40}),
        )
        .await
        .expect("lectura por rango");
    assert!(resultado.contenido.contains("línea 41"));
    assert!(resultado.contenido.contains("línea 80"));
    assert!(!resultado.contenido.contains("línea 81"));
    assert!(resultado.contenido.contains("offset_linea: 81"));
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn file_read_rango_fuera_de_limites_falla_cerrado() {
    let dir = dir_aislada("f4-fuera");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    archivo_de_lineas(&sandbox, "corto.txt", 10);
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFileRead
        .ejecutar(
            &ctx,
            json!({"ruta": "corto.txt", "offset_linea": 50, "limite_lineas": 5}),
        )
        .await
        .expect_err("offset 50 sobre 10 líneas → fuera de rango");
    assert!(error.to_string().contains("fuera de rango"));

    // Un solo parámetro sin el otro: también fail-closed.
    let error2 = ToolFileRead
        .ejecutar(&ctx, json!({"ruta": "corto.txt", "offset_linea": 2}))
        .await
        .expect_err("offset sin límite → error");
    assert!(error2.to_string().contains("juntos"));
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn file_read_sin_rango_conserva_comportamiento_anterior() {
    let dir = dir_aislada("f4-sin-rango");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    archivo_de_lineas(&sandbox, "corto.txt", 3);
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolFileRead
        .ejecutar(&ctx, json!({"ruta": "corto.txt"}))
        .await
        .expect("lectura completa");
    assert!(resultado.contenido.contains("línea 1"));
    assert!(resultado.contenido.contains("línea 3"));
    assert!(
        !resultado.contenido.contains("[lectura de líneas"),
        "sin cabecera de rango"
    );
    // Numerado desde 1 para citar archivo:línea directamente.
    assert!(resultado.contenido.contains("   1| línea 1"));
    assert!(resultado.contenido.contains("   3| línea 3"));
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn file_read_rango_numera_desde_offset() {
    let dir = dir_aislada("f-numerado-rango");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    archivo_de_lineas(&sandbox, "grande.rs", 60);
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let resultado = ToolFileRead
        .ejecutar(
            &ctx,
            json!({"ruta": "grande.rs", "offset_linea": 41, "limite_lineas": 5}),
        )
        .await
        .expect("lectura por rango");
    assert!(resultado.contenido.contains("  41| línea 41"));
    assert!(resultado.contenido.contains("  45| línea 45"));
    assert!(!resultado.contenido.contains("   1| línea 1"));
    std::fs::remove_dir_all(&dir).ok();
}

/* [V65] edit-mismatch / missing-path: el error trae contexto real y acotado
 * para que el modelo corrija en la misma llamada. */

#[tokio::test]
async fn v65_file_patch_ausente_sugiere_ventana_real() {
    let dir = dir_aislada("v65-patch-pista");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox
        .escribir("src/a.rs", "fn uno() { 1 }\nfn dos() -> i32 { 2 }\nfn tres() { 3 }\n")
        .expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "src/a.rs", "buscar": "fn dos() -> i32 { 9 }", "reemplazar": "x"}),
        )
        .await
        .expect_err("sin coincidencias → falla con pista");
    let mensaje = error.to_string();
    assert!(mensaje.contains("No se encontró"), "{mensaje}");
    assert!(mensaje.contains("2| fn dos() -> i32 { 2 }"), "{mensaje}");
    assert!(mensaje.len() <= 4096, "pista acotada: {} bytes", mensaje.len());
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn v65_file_patch_ambiguo_lista_lineas() {
    let dir = dir_aislada("v65-patch-ambiguo");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox.escribir("a.txt", "uno x\ndos\ntres x\n").expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFilePatch
        .ejecutar(&ctx, json!({"ruta": "a.txt", "buscar": "x", "reemplazar": "z"}))
        .await
        .expect_err("ambiguo → falla");
    let mensaje = error.to_string();
    assert!(mensaje.contains("2 veces") && mensaje.contains("líneas 1, 3"), "{mensaje}");
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn v65_ruta_ausente_sugiere_hermanas_reales() {
    let dir = dir_aislada("v65-missing-path");
    let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
    sandbox.escribir("src/utilidades/helpers_archivo.rs", "").expect("escribir");
    sandbox.escribir("src/utilidades/util.rs", "").expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::new(sandbox), &persistencia);

    let error = ToolFileRead
        .ejecutar(&ctx, json!({"ruta": "src/utilidades/helpers.rs"}))
        .await
        .expect_err("ruta ausente → falla con sugerencia");
    let mensaje = error.to_string();
    assert!(mensaje.contains("no existe"), "{mensaje}");
    assert!(mensaje.contains("helpers_archivo.rs"), "{mensaje}");
    assert!(mensaje.contains("util.rs"), "{mensaje}");

    let error = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "src/utilidades/helpers.rs", "buscar": "a", "reemplazar": "b"}),
        )
        .await
        .expect_err("ruta ausente en patch → falla con sugerencia");
    assert!(error.to_string().contains("helpers_archivo.rs"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}

/* [V108] Multi-edición atómica (`ediciones`) y lectura multi-ruta (`rutas`). */

#[tokio::test]
async fn v108_file_patch_ediciones_aplica_todas_y_es_atomico() {
    let dir = dir_aislada("v108-patch-multiple");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    sandbox.escribir("a.txt", "uno\nDOS\ntres\nCUATRO\n").expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::clone(&sandbox), &persistencia);

    let r = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "a.txt", "ediciones": [
                {"buscar": "DOS", "reemplazar": "dos"},
                {"buscar": "CUATRO", "reemplazar": "cuatro"}
            ]}),
        )
        .await
        .expect("ediciones válidas");
    assert!(r.contenido.contains("2 ediciones"), "{}", r.contenido);
    assert_eq!(sandbox.leer("a.txt", 1024).expect("leer").0, "uno\ndos\ntres\ncuatro\n");

    // Si la segunda edición no encuentra su fragmento no se escribe nada.
    let error = ToolFilePatch
        .ejecutar(
            &ctx,
            json!({"ruta": "a.txt", "ediciones": [
                {"buscar": "dos", "reemplazar": "DOS"},
                {"buscar": "no-existe", "reemplazar": "x"}
            ]}),
        )
        .await
        .expect_err("edición ausente → falla");
    assert!(error.to_string().contains("edición 2/2"), "{error}");
    assert_eq!(sandbox.leer("a.txt", 1024).expect("leer").0, "uno\ndos\ntres\ncuatro\n");
    std::fs::remove_dir_all(&dir).ok();
}

#[tokio::test]
async fn v108_file_read_rutas_lee_varios_en_una_llamada() {
    let dir = dir_aislada("v108-read-rutas");
    let sandbox = Arc::new(SandboxArchivos::nuevo(&dir).expect("sandbox"));
    sandbox.escribir("a.txt", "alfa\n").expect("escribir");
    sandbox.escribir("sub/b.txt", "beta\n").expect("escribir");
    let persistencia = crate::contrato_tests::PersistenciaMock::default();
    let ctx = ctx_con_sandbox(Arc::clone(&sandbox), &persistencia);

    let r = ToolFileRead
        .ejecutar(&ctx, json!({"rutas": ["a.txt", "sub/b.txt"]}))
        .await
        .expect("lectura múltiple");
    assert!(r.contenido.contains("[archivo 1/2: a.txt]"), "{}", r.contenido);
    assert!(r.contenido.contains("[archivo 2/2: sub/b.txt]"), "{}", r.contenido);
    assert!(r.contenido.contains("1| alfa") && r.contenido.contains("1| beta"), "{}", r.contenido);
    assert!(r.resumen.contains("2 archivos"), "{}", r.resumen);

    // Una ruta ausente falla nombrando el archivo; `rutas` no va con ventana.
    let error = ToolFileRead
        .ejecutar(&ctx, json!({"rutas": ["a.txt", "no-existe.txt"]}))
        .await
        .expect_err("ruta ausente");
    // Igual que la lectura de un archivo: el error dice que no existe y sugiere
    // las hermanas reales de la raíz (no repite la ruta pedida).
    assert!(error.to_string().contains("no existe"), "{error}");
    assert!(error.to_string().contains("a.txt"), "{error}");
    let error = ToolFileRead
        .ejecutar(&ctx, json!({"rutas": ["a.txt"], "offset_linea": 1, "limite_lineas": 1}))
        .await
        .expect_err("rutas con ventana");
    assert!(error.to_string().contains("offset_linea"), "{error}");
    std::fs::remove_dir_all(&dir).ok();
}
