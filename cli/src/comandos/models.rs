//! `glory-harness models [proveedor]`: proveedores del catálogo con sus
//! modelos y si hay clave configurada (paridad con `opencode models`).

use glory_harness_core::llm::{catalogo_proveedores, LlavesProveedor};

/// ¿Hay al menos una clave configurada para el proveedor del catálogo?
fn tiene_clave(llaves: &LlavesProveedor, id: &str) -> bool {
    match id {
        "groq" => !llaves.groq.is_empty(),
        "deepseek" => !llaves.deepseek.is_empty(),
        "commandcode" => !llaves.commandcode.is_empty(),
        "opencode-go" => !llaves.opencode_go.is_empty(),
        "cerebras" => !llaves.cerebras.is_empty(),
        "sybil" => !llaves.sybil.is_empty(),
        "vllm-sr" => !llaves.vllm_sr.is_empty(),
        _ => false,
    }
}

/// Texto de `models`: proveedores del catálogo con sus modelos y la marca de
/// clave; con filtro, solo ese proveedor.
pub fn texto_modelos(filtro: Option<&str>, con_clave: impl Fn(&str) -> bool) -> String {
    let mut salida = String::new();
    for (id, modelos) in catalogo_proveedores() {
        if filtro.is_some_and(|p| p != id) {
            continue;
        }
        let marca = if con_clave(id) { "clave" } else { "sin clave" };
        salida.push_str(&format!("{id} ({marca}):\n"));
        for modelo in modelos {
            salida.push_str(&format!("  {modelo}\n"));
        }
    }
    salida
}

/// Subcomando `models`: imprime el catálogo con las claves del entorno.
pub fn listar_modelos(args: &[String]) {
    let llaves = LlavesProveedor::from_env();
    let filtro = args.first().map(String::as_str);
    print!("{}", texto_modelos(filtro, |id| tiene_clave(&llaves, id)));
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn texto_modelos_lista_proveedores_y_filtra() {
        let todo = texto_modelos(None, |id| id == "groq");
        assert!(todo.contains("groq (clave):"));
        assert!(todo.contains("  qwen/qwen3.8-27b"));
        assert!(todo.contains("cerebras (sin clave):"));
        let solo = texto_modelos(Some("cerebras"), |_| false);
        assert!(solo.contains("cerebras (sin clave):"));
        assert!(!solo.contains("groq"));
    }
}
