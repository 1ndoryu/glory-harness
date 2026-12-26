/*! `axum-ruta-sintaxis-rs`: parámetros de ruta con la sintaxis del otro axum.

[por que existe] `axum` 0.8 cambió `/:id` por `/{id}` (`matchit` 0.8). Una ruta con la sintaxis
vieja en un axum nuevo no falla al compilar: paniquea al montar el router, en producción.

[por que mira el `Cargo.toml`] `:id` **es correcta** en axum 0.7: marcarla en un proyecto 0.7 es un
falso positivo en serie (todo el taller usa 0.7). La regla lee la versión del proyecto y solo
reclama la sintaxis que ese axum no entiende; si no encuentra el manifiesto, se queda con lo que
es un error en cualquier versión: mezclar `:id` y `{id}` en la misma ruta. */

use std::path::Path;

use regex::Regex;
use std::sync::LazyLock;

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::reglas::apoyo;
use crate::vista::Vista;

static RUTA: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#"\.route\s*\(\s*"([^"]+)""#));
static DOS_PUNTOS: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"/:[a-zA-Z_]"));
static LLAVE: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\{[a-zA-Z_][a-zA-Z0-9_]*\}"));

/// Versión mayor/menor de `axum` que declara el proyecto.
pub type Version = (u32, u32);

/// Hallazgos de la regla sobre las rutas indicadas (regla de árbol: necesita el manifiesto).
pub fn hallazgos(raiz: &Path, rutas: &[String]) -> Vec<Hallazgo> {
    let version = version_axum(raiz);
    let mut salida = Vec::new();
    // La ruta viene del descubrimiento, pero se resuelve y se exige dentro de la raíz: una lista
    // de archivos manipulada no debe leer fuera del proyecto.
    let Ok(base) = raiz.canonicalize() else { return salida };
    for ruta in rutas.iter().filter(|r| r.ends_with(".rs")) {
        let Ok(absoluta) = base.join(ruta).canonicalize() else { continue };
        if !absoluta.starts_with(&base) { continue; }
        let Ok(texto) = std::fs::read_to_string(&absoluta) else { continue };
        let vista = Vista::nueva(Lenguaje::Rust, texto);
        salida.extend(analizar(ruta, &vista, version));
    }
    salida
}

/// Rutas de un archivo que no encajan con la versión de `axum` del proyecto.
fn analizar(ruta: &str, vista: &Vista, version: Option<Version>) -> Vec<Hallazgo> {
    let (Some(patron), Some(dos_puntos), Some(llave)) = (RUTA.as_ref(), DOS_PUNTOS.as_ref(), LLAVE.as_ref())
    else { return Vec::new() };
    let e = vista.estructura(ruta);
    // Primero se recogen todas las rutas del archivo: la mezcla `:id` + `{id}` se juzga sobre el
    // conjunto, no sobre una línea (un router reparte sus rutas en varias líneas).
    let mut rutas: Vec<(usize, String)> = Vec::new();
    for (i, linea) in vista.con_cadenas.split('\n').enumerate() {
        let ln = i + 1;
        if e.en_test(ln) || apoyo::suprimida(ruta, vista, "axum-ruta-sintaxis-rs", ln) { continue; }
        for c in patron.captures_iter(linea) {
            if let Some(m) = c.get(1) { rutas.push((ln, m.as_str().to_owned())); }
        }
    }
    let mezcla = rutas.iter().any(|(_, c)| dos_puntos.is_match(c))
        && rutas.iter().any(|(_, c)| llave.is_match(c));
    let mut salida = Vec::new();
    for (ln, camino) in &rutas {
        let camino = camino.as_str();
        let vieja = dos_puntos.is_match(camino);
        let nueva = llave.is_match(camino);
        let comodin_suelto = camino.contains("*rest") && !camino.contains("{*rest}");
        let motivo = match version {
            // 0.8 y posteriores: `:id` y `*rest` sin llaves paniquean al montar.
            Some((mayor, menor)) if (mayor, menor) >= (0, 8) => {
                if vieja && nueva { "mezcla `:id` y `{id}`; usa una sola sintaxis" }
                else if vieja { "`:id` no existe en axum 0.8: usa `{id}` o paniquea al montar" }
                else if comodin_suelto { "`*rest` sin llave; en axum 0.8 es `{*rest}`" }
                else { continue }
            }
            // 0.7: `{id}` es un segmento literal, no un parámetro; `*rest` sí es válido.
            Some((0, 7)) => {
                if nueva { "`{id}` es la sintaxis de axum 0.8; en 0.7 el parámetro es `:id`" }
                else { continue }
            }
            // Sin manifiesto: solo lo que está mal en cualquier versión.
            _ => {
                if mezcla { "mezcla `:id` y `{id}` en el mismo router; usa una sola sintaxis" }
                else { continue }
            }
        };
        salida.push(Hallazgo::nuevo("axum-ruta-sintaxis-rs", ruta, *ln, format!("`{camino}` {motivo}")));
    }
    salida
}

/// Versión de `axum` declarada en el `Cargo.toml` del proyecto (o de un workspace cercano).
fn version_axum(raiz: &Path) -> Option<Version> {
    buscar_manifiesto(raiz, 0)
}

/// Lee el manifiesto de `dir` y, si no hay versión, mira hasta dos niveles de subcarpetas.
fn buscar_manifiesto(dir: &Path, fondo: usize) -> Option<Version> {
    if let Ok(texto) = std::fs::read_to_string(dir.join("Cargo.toml")) {
        if let Some(v) = version_en(&texto) { return Some(v); }
    }
    if fondo >= 2 { return None; }
    let Ok(entradas) = std::fs::read_dir(dir) else { return None };
    let mut subdirs: Vec<std::path::PathBuf> = entradas.flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter(|p| !matches!(
            p.file_name().and_then(|n| n.to_str()),
            Some("target" | "node_modules" | ".git" | "dist" | "build")
        ))
        .collect();
    subdirs.sort();
    subdirs.iter().find_map(|sub| buscar_manifiesto(sub, fondo + 1))
}

/// `axum = { version = "0.8" }` o `axum = "0.7"` dentro de un `Cargo.toml`.
fn version_en(texto: &str) -> Option<Version> {
    for linea in texto.lines() {
        let t = linea.trim();
        if t.starts_with('#') { continue; }
        let resto = match t.strip_prefix("axum") { Some(r) => r, None => continue };
        // `axum = …` o `axum.workspace = true` (la versión vive en el workspace).
        if !resto.trim_start().starts_with('=') { continue; }
        let Some(ini) = resto.find('"') else { continue };
        let version = resto.get(ini + 1..)?.split('"').next().unwrap_or("");
        let mut partes = version.split('.');
        let mayor: u32 = partes.next()?.trim_start_matches('^').trim_start_matches('~').parse().ok()?;
        let menor: u32 = partes.next().unwrap_or("0").parse().ok()?;
        return Some((mayor, menor));
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn proyecto(dir: &Path, manifiesto: &str, codigo: &str) -> Vec<Hallazgo> {
        let _ = std::fs::remove_dir_all(dir);
        let Ok(()) = std::fs::create_dir_all(dir.join("src")) else { return Vec::new() };
        let _ = std::fs::write(dir.join("Cargo.toml"), manifiesto);
        let _ = std::fs::write(dir.join("src/rutas.rs"), codigo);
        hallazgos(dir, &["src/rutas.rs".to_owned()])
    }

    /// Con axum 0.7, `:id` es correcto y `{id}` sería un segmento literal: la regla se invierte.
    /// Con 0.8, `:id` es el fallo. Sin manifiesto, solo la mezcla.
    #[test]
    fn la_version_del_manifiesto_decide_la_sintaxis() {
        let base = std::env::temp_dir().join(format!("sentinela-axum-{}", std::process::id()));
        let ruta_vieja = "pub fn r() -> Router { Router::new().route(\"/a/:id\", get(uno)) }\n";
        let ruta_nueva = "pub fn r() -> Router { Router::new().route(\"/a/{id}\", get(uno)) }\n";
        assert_eq!(proyecto(&base.join("c7"), "[dependencies]\naxum = \"0.7\"\n", ruta_vieja).len(), 0);
        assert_eq!(proyecto(&base.join("c7b"), "[dependencies]\naxum = \"0.7\"\n", ruta_nueva).len(), 1);
        assert_eq!(proyecto(&base.join("c8"), "[dependencies]\naxum = { version = \"0.8\" }\n", ruta_vieja).len(), 1);
        assert_eq!(proyecto(&base.join("c8b"), "[dependencies]\naxum = { version = \"0.8\" }\n", ruta_nueva).len(), 0);
        let mezcla = "pub fn r() -> Router {\n    Router::new()\n        .route(\"/a/:id\", get(uno))\n        .route(\"/b/{id}\", get(dos))\n}\n";
        assert_eq!(proyecto(&base.join("sin"), "[dependencies]\nserde = \"1\"\n", mezcla).len(), 2);
        let _ = std::fs::remove_dir_all(&base);
    }
}
