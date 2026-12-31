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

/// Convenciones del protocolo del área (SG-216): viven en `salud/protocolo_area.rs` de
/// `sentinela-base`; fuera de ese módulo (sin contar comentarios ni pruebas) no pueden aparecer.
const CONVENCIONES_SUBSTR: &[&str] = &["Agente/", "roadmap.md", "Registro de vueltas", "monocultivo-ok", "depende-de:"];
const CONVENCIONES_EXACTAS: &[&str] = &["Agente", "bucle-", "historico", "Pendientes", "Bloqueos", "Siguiente bloque", "Planes activos", "Contexto", "Vuelta"];
const MODULO_PROTOCOLO: &str = "salud/protocolo_area.rs";

/// Literales de cadena de una línea de código Rust (sin el comentario de línea).
fn literales(linea: &str) -> Vec<String> {
    let codigo = linea.split("//").next().unwrap_or("");
    let mut salida = Vec::new();
    let mut actual = String::new();
    let mut dentro = false;
    let mut escapa = false;
    for c in codigo.chars() {
        if !dentro {
            if c == '"' { dentro = true; }
        } else if escapa {
            actual.push(c);
            escapa = false;
        } else if c == '\\' {
            escapa = true;
        } else if c == '"' {
            salida.push(std::mem::take(&mut actual));
            dentro = false;
        } else {
            actual.push(c);
        }
    }
    salida
}

#[test]
fn base_sin_convenciones_fuera_del_modulo_de_protocolo() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates/");
    let src = raiz.join("sentinela-base").join("src");
    let mut archivos = Vec::new();
    archivos_rs(&src, &mut archivos);
    if archivos.is_empty() {
        // Copia vendorizada de sentinela-core (glory-harness): no trae `sentinela-base`.
        let manifiesto = Path::new(env!("CARGO_MANIFEST_DIR")).to_string_lossy().replace('\\', "/");
        assert!(manifiesto.ends_with("vendor/sentinela-core"), "no se encontraron fuentes en sentinela-base: {}", src.display());
        return;
    }
    let mut hallazgos = Vec::new();
    for ruta in archivos {
        let rel = ruta.strip_prefix(&src).unwrap_or(&ruta).to_string_lossy().replace('\\', "/");
        if rel == MODULO_PROTOCOLO { continue; }
        let Ok(texto) = std::fs::read_to_string(&ruta) else { continue; };
        for (i, linea) in texto.lines().enumerate() {
            if linea.trim_start().starts_with("#[cfg(test)]") { break; }
            for lit in literales(linea) {
                let sub = CONVENCIONES_SUBSTR.iter().any(|p| lit.contains(p));
                let exacta = CONVENCIONES_EXACTAS.iter().any(|p| lit == *p);
                if sub || exacta {
                    hallazgos.push(format!("{rel}:{}: `{lit}`", i + 1));
                }
            }
        }
    }
    assert!(hallazgos.is_empty(), "convenciones de un solo proyecto fuera de `{MODULO_PROTOCOLO}` (usa sus constantes o `[protocolo.bucle]`): {hallazgos:?}");
}

/// Control negativo: el detector ve los literales de código, ignora comentarios y no confunde
/// nombres de regla (`bucle-pendientes`) con la convención (`bucle-`).
#[test]
fn sg216_literales_detecta_convenciones_y_ignora_comentarios() {
    let muestra = r#"let x = "Agente/foo"; // "monocultivo-ok" en comentario"#;
    let lits = literales(muestra);
    assert!(lits.iter().any(|l| l.contains("Agente/")), "{lits:?}");
    assert!(!lits.iter().any(|l| l.contains("monocultivo-ok")), "el comentario no cuenta: {lits:?}");
    let categorias = literales(r#"vec![("bucle-pendientes".into(), 1)]"#);
    assert!(categorias.iter().all(|l| l != "bucle-"), "un nombre de regla no es la convención: {categorias:?}");
    assert!(literales(r#"let r = raiz.join("roadmap.md");"#).iter().any(|l| l == "roadmap.md"));
}
