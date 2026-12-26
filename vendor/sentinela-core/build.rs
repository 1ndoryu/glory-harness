//! SG-128: genera los snippets malo/bueno de `sentinela explicar` desde los fixtures.
//!
//! Cada carpeta de `tests/fixtures/<regla>` tiene testigos `malo.*`/`bueno.*` (o carpetas
//! `malo/`/`bueno/`): se toma la primera linea no vacia de cada uno. Generarlo aqui evita
//! una tabla a mano que se desincroniza de los testigos reales.

use std::path::{Path, PathBuf};

fn primera_linea(ruta: &Path) -> String {
    let Ok(texto) = std::fs::read_to_string(ruta) else { return String::new() };
    let mut lineas = texto.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(primera) = lineas.next() else { return String::new() };
    // Si la primera linea es solo la firma (acaba en `{`), el ejemplo util es la siguiente.
    let texto = if primera.ends_with('{') {
        match lineas.next() { Some(segunda) => format!("{primera} {segunda}"), None => primera.to_owned() }
    } else { primera.to_owned() };
    texto.chars().take(90).collect()
}

fn es_de(ruta: &Path, raiz: &Path, lado: &str) -> bool {
    // El testigo vale por su nombre (`malo.rs`) o por un ancestro (`malo/src/x.ts`).
    let mut dir = ruta.parent();
    while let Some(d) = dir {
        if d.file_name().is_some_and(|n| n.to_string_lossy() == lado) { return true; }
        if d == raiz { break; }
        dir = d.parent();
    }
    ruta.file_name().is_some_and(|n| n.to_string_lossy().starts_with(lado))
}

fn buscar(dir: &Path, raiz: &Path, lado: &str, salida: &mut Vec<PathBuf>) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    let mut rutas: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    rutas.sort();
    for ruta in rutas {
        if ruta.is_dir() { buscar(&ruta, raiz, lado, salida); }
        else if es_de(&ruta, raiz, lado) { salida.push(ruta); }
    }
}

fn main() {
    let manifiesto = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let fixtures = manifiesto.join("tests/fixtures");
    println!("cargo:rerun-if-changed={}", fixtures.display());
    let mut lineas = vec!["pub static SNIPPETS: &[(&str, &str, &str)] = &[".to_owned()];
    let mut carpetas: Vec<PathBuf> = std::fs::read_dir(&fixtures)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    carpetas.sort();
    for carpeta in &carpetas {
        let nombre = carpeta.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let mut malos = Vec::new();
        let mut buenos = Vec::new();
        buscar(carpeta, carpeta, "malo", &mut malos);
        buscar(carpeta, carpeta, "bueno", &mut buenos);
        let malo = malos.first().map_or_else(String::new, |r| primera_linea(r));
        let bueno = buenos.first().map_or_else(String::new, |r| primera_linea(r));
        lineas.push(format!("    ({nombre:?}, {malo:?}, {bueno:?}),"));
    }
    lineas.push("];".to_owned());
    let destino = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default()).join("arr_snippets.rs");
    let _ = std::fs::write(&destino, lineas.join("\n")); // best-effort: sin OUT_DIR no hay snippets y explicar degrada
}
