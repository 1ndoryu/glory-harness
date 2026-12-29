//! Tests de `subagente.rs` (extraídos en V62 para bajar `archivo-enorme`).
use super::*;
use crate::permiso::Permiso;

/// Invariante de seguridad F4: ninguna herramienta de ejecución de
/// comandos ni edición de sistema entra en los perfiles del dominio.
const PROHIBIDAS: &[&str] = &[
    "comando",
    "bash",
    "terminal",
    "exec",
    "system",
    "run_cmd",
    "powershell",
    "sudo",
    "shell",
    "proceso",
    "script",
];

/// Stub de tool para tests de schema (el núcleo no expone un constructor
/// de tools arbitrarias fuera de sus módulos).
struct StubTool {
    id: &'static str,
    efecto: bool,
}

#[async_trait]
impl AgentTool for StubTool {
    fn id(&self) -> &'static str {
        self.id
    }

    fn descripcion(&self) -> &'static str {
        "stub de test"
    }

    fn schema(&self) -> Value {
        json!({
            "type": "function",
            "function": {
                "name": self.id,
                "parameters": { "type": "object", "properties": {} }
            }
        })
    }

    fn efecto(&self) -> bool {
        self.efecto
    }

    async fn ejecutar(
        &self,
        _ctx: &AgentToolContext<'_>,
        _argumentos: Value,
    ) -> Result<AgentToolResult> {
        Ok(AgentToolResult {
            ok: true,
            contenido: "ok".into(),
            resumen: "ok".into(),
            diff: None,
            evento_extra: None,
            consola_id: None,
        })
    }
}

#[test]
fn f4_perfiles_no_incluyen_ejecucion_ni_edicion_de_sistema() {
    for perfil in PERFILES {
        assert!(!perfil.tools.is_empty(), "perfil {} sin tools", perfil.id);
        for id in perfil.tools {
            assert!(
                !PROHIBIDAS.contains(id),
                "perfil {} incluye tool prohibida '{}'",
                perfil.id,
                id
            );
            assert_ne!(
                *id, "task",
                "perfil {} no puede delegar (sin recursión)",
                perfil.id
            );
        }
    }
}

#[test]
fn f4_schema_hijo_excluye_task_y_aplica_whitelist() {
    let mut registry = AgentToolRegistry::new();
    for id in [
        "file_read",
        "file_write",
        "file_patch",
        "file_search",
        "content_search",
        "web_search",
        "todo",
    ] {
        registry.registrar(Box::new(StubTool {
            id,
            efecto: !matches!(
                id,
                "file_read" | "file_search" | "content_search" | "web_search"
            ),
        }));
    }
    registrar_tool_task(&mut registry);
    let perfil = perfil_subagente("redactar").expect("perfil redactar existe");
    let schemas = schema_hijo(&registry, &perfil, "predeterminado");
    let nombres: Vec<&str> = schemas.iter().map(nombre_de_schema).collect();
    assert!(
        !nombres.contains(&"task"),
        "task no puede aparecer en el hijo"
    );
    for id in perfil.tools {
        assert!(
            nombres.contains(id),
            "whitelist '{}' ausente del schema hijo",
            id
        );
    }
    assert!(
        !nombres.contains(&"web_search"),
        "web_search no está en la whitelist de redactar"
    );
}

#[test]
fn f6_programar_tarea_excluida_de_subagentes() {
    /* [318A-16 F6] `programar_tarea` solo la usa el agente principal, como
     * la tool `task` (sin recursión de scheduling desde un hijo). Aunque el
     * registry la tenga registrada, ningún perfil de subagente la expone. */
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(StubTool {
        id: "programar_tarea",
        efecto: true,
    }));
    registrar_tool_task(&mut registry);
    for perfil in perfiles_disponibles() {
        let perfil = perfil_subagente(&perfil).expect("perfil existe");
        let schemas = schema_hijo(&registry, &perfil, "predeterminado");
        let nombres: Vec<&str> = schemas.iter().map(nombre_de_schema).collect();
        assert!(
            !nombres.contains(&"programar_tarea"),
            "el perfil '{}' no puede exponer programar_tarea (solo el principal)",
            perfil.id
        );
    }
}

#[test]
fn f4_schema_hijo_respeta_deny_del_padre() {
    let mut registry = AgentToolRegistry::new();
    registry.registrar(Box::new(StubTool {
        id: "file_write",
        efecto: true,
    }));
    registry.registrar(Box::new(StubTool {
        id: "file_read",
        efecto: false,
    }));
    registrar_tool_task(&mut registry);
    registry.establecer_permiso("file_write", Some(Permiso::Deny));
    let perfil = perfil_subagente("redactar").expect("perfil redactar existe");
    let schemas = schema_hijo(&registry, &perfil, "predeterminado");
    let nombres: Vec<&str> = schemas.iter().map(nombre_de_schema).collect();
    assert!(
        !nombres.contains(&"file_write"),
        "deny del padre debe excluir la tool del schema hijo (herencia F3)"
    );
    assert!(nombres.contains(&"file_read"));
}

#[test]
fn f4_profundidad_maxima_uno() {
    assert!(profundidad_permitida(0));
    assert!(!profundidad_permitida(1));
    assert!(!profundidad_permitida(2));
}

#[test]
fn f4_concurrencia_tope_dos() {
    assert!(concurrencia_permitida(0));
    assert!(concurrencia_permitida(1));
    assert!(
        !concurrencia_permitida(2),
        "con 2 sesiones hijas activas la tercera se rechaza"
    );
    assert_eq!(CONCURRENTES_MAX_SUBAGENTES, 2);
}

#[test]
fn f4_presupuesto_efectivo_valida_max_pasos() {
    assert_eq!(presupuesto_efectivo(8, None).expect("default"), 8);
    assert_eq!(presupuesto_efectivo(8, Some(3)).expect("recortado"), 3);
    assert!(
        presupuesto_efectivo(8, Some(0)).is_err(),
        "0 fuera de rango"
    );
    assert!(
        presupuesto_efectivo(8, Some(17)).is_err(),
        "17 supera el límite absoluto"
    );
    let error = presupuesto_efectivo(8, Some(0)).expect_err("error");
    assert!(error.to_string().contains("max_pasos"));
}

#[test]
fn f4_schema_task_usa_vocabulario_del_plan() {
    let mut registry = AgentToolRegistry::new();
    registrar_tool_task(&mut registry);
    let schema = registry
        .schemas_openai(None, "predeterminado")
        .into_iter()
        .find(|s| nombre_de_schema(s) == "task")
        .expect("schema de task presente");
    let props = schema["function"]["parameters"]["properties"]
        .as_object()
        .expect("properties");
    for clave in ["agente", "objetivo", "contexto", "max_pasos"] {
        assert!(props.contains_key(clave), "faltó el parámetro '{clave}'");
    }
    let requeridos = schema["function"]["parameters"]["required"]
        .as_array()
        .expect("required");
    let requeridos: Vec<&str> = requeridos.iter().filter_map(Value::as_str).collect();
    assert_eq!(requeridos, vec!["agente", "objetivo"]);
    assert!(!props.contains_key("perfil"), "vocabulario viejo eliminado");
    assert!(!props.contains_key("instruccion"));
}

#[test]
fn f4_task_en_schema_padre_y_resumen_acotado() {
    let mut registry = AgentToolRegistry::new();
    registrar_tool_task(&mut registry);
    let schemas = registry.schemas_openai(None, "predeterminado");
    assert!(
        schemas.iter().any(|s| nombre_de_schema(s) == "task"),
        "el padre debe ver la tool task en su schema"
    );

    let largo = "x".repeat(5_000);
    let acotado = resumen_acotado(&largo);
    assert!(acotado.chars().count() <= RESUMEN_SUBAGENTE_MAX_CHARS + 50);
    assert!(acotado.contains("truncado"));
    assert_eq!(resumen_acotado("corto"), "corto");
}

/* E2E determinista (fixture, sin proveedor): el camino completo que ve el
 * padre — sesión hija → `ResultadoSubagente` → `enmarcar_resultado_para_padre`
 * — produce el `AgentToolResult` con el resumen acotado, y el corte por
 * presupuesto se marca `[SUBAGENTE PARCIAL …]` con el nº de pasos usados
 * (el padre puede pedir retomar; nunca un falso éxito). */
#[test]
fn f4_e2e_fixture_resultado_estructurado_hacia_el_padre() {
    let completo = enmarcar_resultado_para_padre(ResultadoSubagente {
        ok: true,
        resumen: "Leí `core/src/subagente.rs`: implementa la tool task…".into(),
        parcial: false,
        pasos_usados: 3,
    });
    assert!(completo.ok);
    assert!(completo.contenido.contains("Leí `core/src/subagente.rs`"));
    assert!(
        !completo.contenido.contains("PARCIAL"),
        "sin corte por presupuesto no hay marcador parcial"
    );
    assert_eq!(completo.diff, None);

    let parcial = enmarcar_resultado_para_padre(ResultadoSubagente {
        ok: true,
        resumen: "Empecé la lectura; falta el módulo `runtime.rs`.".into(),
        parcial: true,
        pasos_usados: 8,
    });
    assert!(parcial
        .contenido
        .contains("[SUBAGENTE PARCIAL — presupuesto agotado en 8 pasos]"));
    assert!(parcial.contenido.contains("falta el módulo"));

    let rechazado = enmarcar_resultado_para_padre(ResultadoSubagente {
        ok: false,
        resumen: "tope de subagentes concurrentes alcanzado (2)".into(),
        parcial: false,
        pasos_usados: 0,
    });
    assert!(!rechazado.ok);
    assert_eq!(rechazado.contenido, rechazado.resumen);
}
