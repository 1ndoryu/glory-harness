//! [V40] Tests del prompt por capas y del bloque `[ENTORNO]` dinámico
//! (extraídos de `runtime/mod.rs` para bajar el tamaño efectivo del archivo).
//! El system prompt es estable (sin `[ENTORNO]`); el entorno viaja al final
//! del mensaje del usuario con fecha inyectada para aserciones deterministas.

/* [318A-15 F1] Tests del prompt por capas. [V40] El system prompt es
 * estable (sin [ENTORNO]); el bloque dinámico [ENTORNO] se ensambla aparte
 * con fecha inyectada para que las aserciones sean deterministas. */

use super::construccion::TurnoConfig;
use super::{
    bloque_entorno, ensamblar_prompt_sistema, info_git, mensaje_usuario_con_entorno,
};
use crate::context::{CIERRE_ENTORNO, CIERRE_REGLAS, MARCA_ENTORNO, MARCA_REGLAS};

fn config_con_workspace(workspace: Option<&str>) -> TurnoConfig {
    TurnoConfig {
        workspace: workspace.map(str::to_owned),
        ..TurnoConfig::default()
    }
}

/// Directorio temporal único por test (bajo el temp del sistema), para
/// ejercitar la detección git sin tocar el árbol del proyecto.
fn dir_temporal(nombre: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gh-f1-{}-{}-{nombre}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("crear dir temporal");
    dir
}

#[test]
fn prompt_fixture_turno_estable_y_bloque_entorno() {
    /* Fixture del E2E: un turno que inyecta reglas en la ranura y un
     * workspace real; el system prompt queda estable (sin [ENTORNO]) y el
     * bloque de entorno lleva fecha, workspace, modelo y cierre. */
    let config = config_con_workspace(Some("C:/workspace/fixture-proyecto"));
    let reglas = "Regla de prueba: los cambios se describen en español.";
    let prompt = ensamblar_prompt_sistema(&config, reglas);
    let entorno = bloque_entorno(&config, "2026-09-03");

    assert!(
        !prompt.contains(MARCA_ENTORNO),
        "el system prompt no lleva [ENTORNO] dinámico"
    );
    assert!(
        prompt.contains(MARCA_REGLAS),
        "marca [REGLAS] presente con contenido"
    );
    assert!(prompt.contains(CIERRE_REGLAS), "cierre [/REGLAS] presente");
    assert!(prompt.contains(reglas), "contenido de reglas presente");

    assert!(entorno.contains(MARCA_ENTORNO), "marca [ENTORNO] presente");
    assert!(
        entorno.contains(CIERRE_ENTORNO),
        "cierre [/ENTORNO] presente"
    );
    assert!(entorno.contains("Fecha: 2026-09-03"), "fecha inyectada");
    assert!(
        entorno.contains("Workspace: C:/workspace/fixture-proyecto"),
        "workspace inyectado"
    );
    assert!(
        entorno.contains("Modelo activo"),
        "modelo activo en el entorno"
    );
    assert!(
        entorno.contains("Git: no"),
        "sin repo en el fixture → Git: no"
    );

    let mensaje = mensaje_usuario_con_entorno("Haz la tarea", &config, "2026-09-03");
    assert!(
        mensaje.starts_with("Haz la tarea\n\n"),
        "el mensaje original va primero"
    );
    assert!(mensaje.contains(MARCA_ENTORNO), "entorno anexado al usuario");
}

#[test]
fn prefijo_estable_entre_workspaces_y_fechas() {
    /* [V40] El prefijo cacheable (system prompt + reglas) no depende del
     * workspace ni de la fecha; solo el bloque [ENTORNO] cambia. */
    let uno = config_con_workspace(Some("C:/workspace/uno"));
    let dos = config_con_workspace(Some("C:/workspace/dos"));
    let prompt_uno = ensamblar_prompt_sistema(&uno, "regla común");
    let prompt_dos = ensamblar_prompt_sistema(&dos, "regla común");
    assert_eq!(
        prompt_uno, prompt_dos,
        "el system prompt es idéntico entre workspaces"
    );
    assert_ne!(
        bloque_entorno(&uno, "2026-09-03"),
        bloque_entorno(&dos, "2026-09-04"),
        "el entorno sí lleva fecha/workspace"
    );
}

#[test]
fn capa_reglas_vacia_no_deja_marcador_huerfano() {
    let config = config_con_workspace(None);
    let prompt = ensamblar_prompt_sistema(&config, "   ");
    let entorno = bloque_entorno(&config, "2026-09-03");

    assert!(
        !prompt.contains(MARCA_REGLAS),
        "sin [REGLAS] huérfano cuando la capa está vacía"
    );
    assert!(!prompt.contains(CIERRE_REGLAS));
    assert!(entorno.contains(MARCA_ENTORNO));
    assert!(
        entorno.contains("Workspace: (no disponible)"),
        "sin workspace no se inventa una ruta (no cae al cwd del proceso)"
    );
}

#[test]
fn capas_estaticas_en_orden_y_entorno_aparte() {
    let config = config_con_workspace(Some("C:/workspace/x"));
    let prompt = ensamblar_prompt_sistema(&config, "una regla");
    let entorno = bloque_entorno(&config, "2026-09-03");

    let base = prompt.find("DIRECTRICES:").expect("capa base presente");
    let reglas = prompt.find(MARCA_REGLAS).expect("ranura reglas presente");
    assert!(base < reglas, "orden base → reglas");
    assert!(
        !prompt.contains(MARCA_ENTORNO),
        "el entorno no rompe el prefijo estable"
    );
    let marca = entorno.find(MARCA_ENTORNO).expect("entorno presente");
    let modelo = entorno.find("Modelo activo").expect("modelo presente");
    assert!(marca < modelo, "orden [ENTORNO] → modelo");
}

#[test]
fn bloque_entorno_del_runtime_lleva_fecha_iso() {
    /* El camino real del turno usa `fecha_hoy()`; verificamos el formato
     * sin depender del reloj (determinismo): "Fecha: AAAA-MM-DD". */
    let config = config_con_workspace(None);
    let fecha = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let entorno = bloque_entorno(&config, &fecha);
    assert!(entorno.contains(&format!("Fecha: {fecha}")));
}

#[test]
fn info_git_detecta_rama_y_ausencia_de_repo() {
    let repo = dir_temporal("git-rama");
    std::fs::create_dir_all(repo.join(".git")).expect("crear .git");
    std::fs::write(repo.join(".git").join("HEAD"), "ref: refs/heads/main\n")
        .expect("escribir HEAD");
    let rama = info_git(repo.to_str().expect("ruta utf8"));
    assert_eq!(rama.as_deref(), Some("main"));
    std::fs::remove_dir_all(&repo).ok();

    let sin_repo = dir_temporal("sin-repo");
    let rama = info_git(sin_repo.to_str().expect("ruta utf8"));
    assert_eq!(rama, None);
    std::fs::remove_dir_all(&sin_repo).ok();
}
