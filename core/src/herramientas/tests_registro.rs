//! Tests de `registro.rs` (extraídos en V62 para bajar `archivo-enorme`).
use super::*;
use serde_json::json;

/* [V62] Descripciones concisas: el schema viaja en cada petición, así que
 * cada tool se describe en una sola línea (sin escapes rotos: ningún
 * backslash literal) y con tope de longitud. write/patch siguen anunciando
 * cuándo usar cada una. */
#[test]
fn descripciones_concisas_sin_escapes_rotos() {
    let descripciones: [(&str, &'static str); 8] = [
        (
            "file_read",
            crate::tools_archivo::ToolFileRead.descripcion(),
        ),
        (
            "file_write",
            crate::tools_archivo::ToolFileWrite.descripcion(),
        ),
        (
            "file_patch",
            crate::tools_archivo::ToolFilePatch.descripcion(),
        ),
        (
            "file_search",
            crate::tools_archivo::ToolFileSearch.descripcion(),
        ),
        (
            "content_search",
            crate::content_search::ToolContentSearch.descripcion(),
        ),
        ("web_search", crate::tools_web::ToolWebSearch.descripcion()),
        ("todo", crate::todo::ToolTodo.descripcion()),
        ("repo_map", crate::repo_map::ToolRepoMap.descripcion()),
    ];
    for (nombre, d) in descripciones {
        assert!(!d.is_empty(), "{nombre}: descripción vacía");
        assert!(
            !d.contains('\\'),
            "{nombre}: backslash literal = escape roto en la descripción"
        );
        assert!(
            !d.contains('\n'),
            "{nombre}: descripción de una sola línea (ahorro de schema)"
        );
        assert!(
            d.chars().count() <= 240,
            "{nombre}: descripción demasiado larga ({} chars)",
            d.chars().count()
        );
    }
    let escribir = crate::tools_archivo::ToolFileWrite.descripcion();
    assert!(
        escribir.contains("file_patch"),
        "file_write remite a file_patch para cambios puntuales"
    );
    let parche = crate::tools_archivo::ToolFilePatch.descripcion();
    assert!(
        parche.contains("ÚNICO") && parche.contains("file_write"),
        "file_patch exige old único y remite a file_write si es ambiguo"
    );
}

struct ToolEcho;

#[async_trait]
impl AgentTool for ToolEcho {
    fn id(&self) -> &'static str {
        "echo"
    }
    fn descripcion(&self) -> &'static str {
        "Devuelve el texto recibido"
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {"texto": {"type": "string"}},
            "required": ["texto"]
        })
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let texto = argumentos["texto"].as_str().unwrap_or("").to_string();
        Ok(AgentToolResult::ok(texto.clone(), "echo"))
    }
}

#[tokio::test]
async fn registra_y_lista_schemas() {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(ToolEcho));
    assert_eq!(registry.ids(), vec!["echo"]);
    let schemas = registry.schemas_openai(None, "predeterminado");
    assert_eq!(schemas.len(), 1);
    assert_eq!(schemas[0]["function"]["name"], "echo");
}

/* [318A-15 F3] Permisos por tool: herencia default→conversación,
 * deny fuera del schema. */
struct ToolEfecto;

#[async_trait]
impl AgentTool for ToolEfecto {
    fn id(&self) -> &'static str {
        "escribir_demo"
    }
    fn descripcion(&self) -> &'static str {
        "Escribe algo (demo con efecto)"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object", "properties": {} })
    }
    fn efecto(&self) -> bool {
        true
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        _argumentos: Value,
    ) -> Result<AgentToolResult> {
        Ok(AgentToolResult::ok("escrito", "escribir_demo"))
    }
}

#[test]
fn f3_default_del_modo_por_tool_segun_efecto() {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(ToolEfecto));
    registry.registrar(Box::new(ToolEcho));
    assert_eq!(
        registry.permiso_para("escribir_demo", "predeterminado"),
        Permiso::Ask,
        "efecto en predeterminado → ask"
    );
    assert_eq!(
        registry.permiso_para("echo", "predeterminado"),
        Permiso::Allow,
        "sin efecto en predeterminado → allow"
    );
    assert_eq!(
        registry.permiso_para("escribir_demo", "meta"),
        Permiso::Deny,
        "efecto en meta → deny"
    );
    assert_eq!(
        registry.permiso_para("escribir_demo", "autonomo"),
        Permiso::Allow,
        "efecto en autonomo → allow"
    );
}

#[test]
fn f3_override_de_conversacion_gana_al_default_y_se_puede_restaurar() {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(ToolEfecto));
    /* predeterminado → ask; la conversación lo fuerza a deny. */
    assert_eq!(
        registry.permiso_para("escribir_demo", "predeterminado"),
        Permiso::Ask
    );
    registry.establecer_permiso("escribir_demo", Some(Permiso::Deny));
    assert_eq!(
        registry.permiso_para("escribir_demo", "predeterminado"),
        Permiso::Deny
    );
    /* Restaurar (None) vuelve al default del modo. */
    registry.establecer_permiso("escribir_demo", None);
    assert_eq!(
        registry.permiso_para("escribir_demo", "predeterminado"),
        Permiso::Ask
    );
    /* Allow explícito gana incluso al deny del modo meta. */
    registry.establecer_permiso("escribir_demo", Some(Permiso::Allow));
    assert_eq!(
        registry.permiso_para("escribir_demo", "meta"),
        Permiso::Allow
    );
}

#[test]
fn f3_deny_silencioso_quita_la_tool_del_schema() {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(ToolEfecto));
    registry.registrar(Box::new(ToolEcho));
    let nombres = |schemas: &[Value]| -> Vec<String> {
        schemas
            .iter()
            .filter_map(|s| s["function"]["name"].as_str().map(String::from))
            .collect()
    };
    /* En modo meta la tool con efecto no se ofrece (no solo policy). */
    let schemas_meta = registry.schemas_openai(None, "meta");
    assert!(!nombres(&schemas_meta).contains(&"escribir_demo".to_string()));
    assert!(nombres(&schemas_meta).contains(&"echo".to_string()));
    /* En predeterminado sí aparece (ask) pero con deny por override
     * desaparece. */
    assert!(nombres(&registry.schemas_openai(None, "predeterminado"))
        .contains(&"escribir_demo".to_string()));
    registry.establecer_permiso("escribir_demo", Some(Permiso::Deny));
    let schemas = registry.schemas_openai(None, "predeterminado");
    assert!(!nombres(&schemas).contains(&"escribir_demo".to_string()));
    assert!(nombres(&schemas).contains(&"echo".to_string()));
}

#[test]
fn valida_argumentos_requeridos() {
    let schema = json!({
        "type": "object",
        "properties": {"texto": {"type": "string"}},
        "required": ["texto"]
    });
    let err = validar_contra_schema(schema.clone(), &json!({})).unwrap_err();
    assert!(err.to_string().contains("requerido"));
    // Con el argumento presente, pasa.
    assert!(validar_contra_schema(schema, &json!({ "texto": "hola" })).is_ok());
    // No-objeto rechazado.
    assert!(validar_contra_schema(json!({}), &json!([1, 2])).is_err());
}

/* [318A-16 F1] Motor de reglas v2 integrado en el registro: fixture
 * determinista (sin LLM) que ejercita clasificación por argumentos,
 * evaluación findLast y ocultado de schema por regla deny. */

struct StubFileWrite;

#[async_trait]
impl AgentTool for StubFileWrite {
    fn id(&self) -> &'static str {
        "file_write"
    }
    fn descripcion(&self) -> &'static str {
        "Escribe un archivo (stub F1)"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object", "properties": { "ruta": {"type": "string"} } })
    }
    fn efecto(&self) -> bool {
        true
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        _argumentos: Value,
    ) -> Result<AgentToolResult> {
        Ok(AgentToolResult::ok("escrito", "file_write"))
    }
}

struct StubWeb;

#[async_trait]
impl AgentTool for StubWeb {
    fn id(&self) -> &'static str {
        "web_search"
    }
    fn descripcion(&self) -> &'static str {
        "Busca en la web (stub F1)"
    }
    fn schema(&self) -> Value {
        json!({ "type": "object", "properties": { "query": {"type": "string"} } })
    }
    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        _argumentos: Value,
    ) -> Result<AgentToolResult> {
        Ok(AgentToolResult::ok("resultados", "web_search"))
    }
}

fn registry_con_fixture() -> AgentToolRegistry {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(StubFileWrite));
    registry.registrar(Box::new(StubWeb));
    registry
}

#[test]
fn f1_escribir_dentro_permitido_por_regla_fuera_pide_aprobacion() {
    /* Criterio del plan: regla allow por categoría con patrón de
     * escritura dentro del árbol del proyecto (src/) permite escribir
     * AUNQUE el default del modo sea ask, y una escritura FUERA sin
     * regla sigue pidiendo aprobación. Sin LLM: la decisión es pura
     * sobre la llamada. */
    let registry = registry_con_fixture();
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva(
        "escritura",
        "src/**",
        Permiso::Allow,
    ));
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/main.rs" }),
            "predeterminado"
        ),
        Permiso::Allow,
        "regla allow de categoría gana al ask del modo (criterio F1)"
    );
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "../fuera.txt" }),
            "predeterminado"
        ),
        Permiso::Ask,
        "escritura fuera del workspace sin regla → sigue pidiendo aprobación"
    );
}

#[test]
fn f1_deny_de_escritura_fuera_no_afecta_lecturas_ni_escrituras_dentro() {
    /* Patrón `**`: la clase entera (los valores de rutas fuera llevan
     * separador, y `*` no cruza `/` — glob(7), igual que las referencias). */
    let registry = registry_con_fixture();
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva(
        "escritura_fuera_repo",
        "**",
        Permiso::Deny,
    ));
    assert_eq!(
        registry.permiso_para_llamada("file_write", &json!({ "ruta": "../x.txt" }), "autonomo"),
        Permiso::Deny,
        "deny fuera gana incluso en modo autonomo (fail-closed)"
    );
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/x.txt" }),
            "autonomo"
        ),
        Permiso::Allow,
        "la regla deny de FUERA no bloquea la escritura dentro"
    );
    assert_eq!(
        registry.permiso_para_llamada("file_read", &json!({ "ruta": "notas.md" }), "autonomo"),
        Permiso::Allow
    );
}

#[test]
fn f1_deny_de_categoria_con_patron_asterisco_oculta_la_tool_del_schema() {
    /* opencode `visibleTools`: una regla deny con patrón `*` retira la
     * tool del schema (no solo policy). */
    let registry = registry_con_fixture();
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva("red", "*", Permiso::Deny));
    let nombres: Vec<String> = registry
        .schemas_openai(None, "predeterminado")
        .iter()
        .filter_map(|s| s["function"]["name"].as_str().map(String::from))
        .collect();
    assert!(
        !nombres.contains(&"web_search".to_string()),
        "deny red:* oculta web_search del schema: {nombres:?}"
    );
    assert!(
        nombres.contains(&"file_write".to_string()),
        "la deny de red no oculta las tools de archivo"
    );
}

#[test]
fn f1_regla_allow_no_tapa_deny_mas_reciente_para_subconjunto() {
    /* Plan: "regla 'git *' no tapa 'git push' cuando existe una regla
     * deny más específica" — con el wildcard propio sobre la categoría
     * `comando` cuando la tool exista (F3); aquí el mismo principio con
     * rutas: deny más reciente y más estrecha gana a allow genérico. */
    let registry = registry_con_fixture();
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva(
        "escritura",
        "**",
        Permiso::Allow,
    ));
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva(
        "escritura",
        "**/secretos/**",
        Permiso::Deny,
    ));
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/main.rs" }),
            "predeterminado"
        ),
        Permiso::Allow
    );
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/secretos/claves.rs" }),
            "predeterminado"
        ),
        Permiso::Deny,
        "la deny más reciente y específica gana (findLast)"
    );
}

#[test]
fn f1_override_deny_de_conversacion_gana_a_regla_allow() {
    let registry = registry_con_fixture();
    registry.establecer_regla(crate::regla::ReglaPermiso::nueva(
        "escritura",
        "**",
        Permiso::Allow,
    ));
    /* El usuario deniega la tool en la conversación (F3): fail-closed,
     * ninguna regla la vuelve a abrir. */
    registry.establecer_permiso("file_write", Some(Permiso::Deny));
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/x.rs" }),
            "predeterminado"
        ),
        Permiso::Deny
    );
}

/* [318A-16 F2] Canal de aprobación explícito (Rechazar / Permitir una
 * vez / Permitir siempre): fixture determinista sobre el registro, sin
 * LLM. Las peticiones llevan id; la respuesta aplica token de una vez o
 * regla F1 de la CLASE derivada. */

fn peticion_file_write(id: &str, ruta: &str) -> PeticionAprobacion {
    let registry = registry_con_fixture();
    PeticionAprobacion::nueva(
        id,
        "file_write",
        json!({ "ruta": ruta }),
        registry.clasificar_llamada("file_write", &json!({ "ruta": ruta })),
    )
}

#[test]
fn f2_aprobar_una_vez_ejecuta_y_consume_el_token() {
    let registry = registry_con_fixture();
    let llamada = |ruta: &str| {
        registry.permiso_para_llamada("file_write", &json!({ "ruta": ruta }), "predeterminado")
    };
    assert_eq!(llamada("src/a.rs"), Permiso::Ask, "base: ask");
    registry.registrar_peticion(peticion_file_write("p1", "src/a.rs"));
    let desperto = registry
        .responder_peticion("p1", RespuestaAprobacion::Aprobar)
        .expect("responde p1");
    assert!(!desperto, "entre-turnos: nadie aguarda la petición");
    assert_eq!(
        llamada("src/a.rs"),
        Permiso::Allow,
        "permitida una vez: el re-envío del turno ejecuta sin preguntar"
    );
    assert_eq!(
        llamada("src/a.rs"),
        Permiso::Ask,
        "token consumido: la siguiente petición vuelve a preguntar"
    );
}

#[test]
fn f2_siempre_crea_regla_de_clase_que_no_vuelve_a_preguntar() {
    let registry = registry_con_fixture();
    let llamada = |ruta: &str| {
        registry.permiso_para_llamada("file_write", &json!({ "ruta": ruta }), "predeterminado")
    };
    registry.registrar_peticion(peticion_file_write("p2", "src/a.rs"));
    let desperto = registry
        .responder_peticion("p2", RespuestaAprobacion::Siempre)
        .expect("responde p2");
    assert!(!desperto, "entre-turnos: nadie aguarda la petición");
    /* Misma CLASE (escritura dentro del workspace), distinto valor: ya no
     * pregunta — el "siempre" recuerda el tipo, no el comando exacto. */
    assert_eq!(llamada("src/b.rs"), Permiso::Allow);
    assert_eq!(llamada("src/sub/c.rs"), Permiso::Allow);
    /* La clase fuera del workspace sigue pidiendo aprobación. */
    assert_eq!(llamada("../fuera.txt"), Permiso::Ask);
}

#[test]
fn f2_rechazar_crea_regla_deny_de_clase_y_no_reintenta() {
    let registry = registry_con_fixture();
    let llamada = |ruta: &str| {
        registry.permiso_para_llamada("file_write", &json!({ "ruta": ruta }), "predeterminado")
    };
    registry.registrar_peticion(peticion_file_write("p3", "../fuera.txt"));
    let desperto = registry
        .responder_peticion("p3", RespuestaAprobacion::Rechazar)
        .expect("responde p3");
    assert!(!desperto, "entre-turnos: nadie aguarda la petición");
    assert_eq!(
        llamada("../otro.txt"),
        Permiso::Deny,
        "la clase escritura_fuera_repo queda denegada (no solo el archivo)"
    );
    assert_eq!(
        llamada("src/a.rs"),
        Permiso::Ask,
        "la deny de fuera no afecta las escrituras dentro"
    );
}

#[test]
fn f2_aprobacion_una_vez_sembrada_se_consume_en_la_primera_llamada_igual() {
    let registry = registry_con_fixture();
    let llamada = |ruta: &str| {
        registry.permiso_para_llamada("file_write", &json!({ "ruta": ruta }), "predeterminado")
    };
    /* Consumidor con runtime por turno (PT): siembra sin petición. */
    registry.aprobacion_una_vez("escritura", "src/a.rs");
    assert_eq!(
        llamada("src/a.rs"),
        Permiso::Allow,
        "siembra: ejecuta sin preguntar"
    );
    assert_eq!(
        llamada("src/a.rs"),
        Permiso::Ask,
        "token consumido: vuelve a preguntar"
    );
}

#[test]
fn f2_respuesta_a_id_desconocido_es_error() {
    let registry = registry_con_fixture();
    let err = registry
        .responder_peticion("no-existe", RespuestaAprobacion::Siempre)
        .expect_err("id desconocido debe fallar");
    assert!(err.contains("desconocida o ya respondida"), "{err}");
    assert!(registry.peticiones_pendientes().is_empty());
}

#[test]
fn f2_registrar_peticion_de_la_misma_tool_supersede_la_anterior() {
    let registry = registry_con_fixture();
    registry.registrar_peticion(peticion_file_write("p-old", "src/a.rs"));
    registry.registrar_peticion(peticion_file_write("p-nueva", "src/b.rs"));
    let pendientes = registry.peticiones_pendientes();
    assert_eq!(
        pendientes.len(),
        1,
        "la petición vieja deja de estar pendiente"
    );
    assert_eq!(pendientes[0].id, "p-nueva");
}

/* [129A-3] Espera en turno: el turno pausa en la petición y la respuesta
 * despierta al que aguarda (sin LLM: registro + respuesta + receptor).
 * `Aprobar` en espera NO deja token (la ejecución directa del turno
 * reanudado ya es la única vez); en modo entre-turnos el token se
 * conserva porque la ejecución ocurre en el turno siguiente. */

#[test]
fn espera_en_turno_apagada_por_defecto_y_sin_canal() {
    let registry = registry_con_fixture();
    assert!(!registry.espera_aprobacion_en_turno());
    assert!(registry
        .registrar_peticion(peticion_file_write("p-w0", "src/a.rs"))
        .is_none());
}

#[test]
fn espera_en_turno_aprobar_despierta_sin_dejar_token() {
    let registry = registry_con_fixture();
    registry.fijar_espera_aprobacion_en_turno(true);
    let mut rx = registry
        .registrar_peticion(peticion_file_write("p-w1", "src/a.rs"))
        .expect("modo espera crea canal");
    let desperto = registry
        .responder_peticion("p-w1", RespuestaAprobacion::Aprobar)
        .expect("responde p-w1");
    assert!(desperto, "en espera: despierta al turno que aguarda");
    assert_eq!(
        rx.try_recv().expect("despierta al que aguarda"),
        RespuestaAprobacion::Aprobar
    );
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "src/a.rs" }),
            "predeterminado"
        ),
        Permiso::Ask,
        "sin token remanente: la ejecución directa ya consumió la única vez"
    );
    assert!(registry.peticiones_pendientes().is_empty());
}

#[test]
fn espera_en_turno_rechazar_despierta_y_deniega_la_clase() {
    let registry = registry_con_fixture();
    registry.fijar_espera_aprobacion_en_turno(true);
    let mut rx = registry
        .registrar_peticion(peticion_file_write("p-w2", "../fuera.txt"))
        .expect("modo espera crea canal");
    let desperto = registry
        .responder_peticion("p-w2", RespuestaAprobacion::Rechazar)
        .expect("responde p-w2");
    assert!(desperto, "en espera: despierta al turno que aguarda");
    assert_eq!(
        rx.try_recv().expect("despierta al que aguarda"),
        RespuestaAprobacion::Rechazar
    );
    assert_eq!(
        registry.permiso_para_llamada(
            "file_write",
            &json!({ "ruta": "../otro.txt" }),
            "predeterminado"
        ),
        Permiso::Deny,
        "el rechazo en espera también crea la regla deny de la clase"
    );
}
