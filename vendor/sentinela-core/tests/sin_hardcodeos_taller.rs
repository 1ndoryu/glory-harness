//! Regresión P1: el núcleo público (`sentinela-core` y `sentinela-alcance`) no debe nombrar
//! infraestructura privada del taller; los nombres de máquina/cola viven en la capa `[taller]`.

use std::path::{Path, PathBuf};

const PROHIBIDOS: &[&str] = &["dev66", "cm-heavy", "area-trabajo", "VPS compartida"];

fn archivos_rs(dir: &Path, salida: &mut Vec<PathBuf>) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            archivos_rs(&ruta, salida);
        } else if ruta.extension().is_some_and(|e| e == "rs") {
            salida.push(ruta);
        }
    }
}

#[test]
fn core_manifiesto_autonomo() {
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let texto = std::fs::read_to_string(&ruta).expect("Cargo.toml de sentinela-core");
    assert!(!texto.contains(".workspace = true"), "sentinela-core debe vendorizarse sin heredar del workspace: {}", ruta.display());
    assert!(texto.contains("license = \"MIT OR Apache-2.0\""), "licencia pública explícita en sentinela-core");
    assert!(texto.contains("[lints.rust]") && texto.contains("[lints.clippy]"), "lints explícitos para consumidores externos");
}

#[test]
fn core_y_alcance_sin_nombres_del_taller() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let mut archivos = Vec::new();
    for crate_ in ["sentinela-core", "sentinela-alcance"] {
        archivos_rs(&raiz.join(crate_).join("src"), &mut archivos);
    }
    assert!(!archivos.is_empty(), "no se encontraron fuentes en core/alcance");
    for ruta in archivos {
        let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
        for prohibido in PROHIBIDOS {
            assert!(!texto.contains(prohibido), "{} contiene el nombre privado `{prohibido}`", ruta.display());
        }
    }
}
