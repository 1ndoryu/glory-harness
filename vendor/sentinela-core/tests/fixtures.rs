//! Cada regla se prueba contra sus testigos: `tests/fixtures/<regla>/malo.*` debe dispararla y
//! `bueno.*` no.
//!
//! [por que por archivo y no un árbol entero] Una regla que solo funciona en el árbol completo
//! esconde la que no funciona sola. El motor analiza un archivo igual que en una pasada real
//! (`Vista` + reglas), así que el testigo mide el mismo camino que producción.
//!
//! [por que los fixtures no se autovigilan] `descubrir::es_tecnico` salta `tests/fixtures`: el
//! código malo de los testigos es intencionado y no debe contar como deuda del repo.

use std::error::Error;
use std::path::{Path, PathBuf};

use sentinela_core::descubrir::Descubierto;
use sentinela_core::lenguaje::Lenguaje;
use sentinela_core::motor;
use sentinela_core::reglas::TODAS;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// Testigos de una regla que estén en disco, en orden estable.
///
/// [por que recursivo] Una regla que depende de la ruta (`handler-accede-bd-rs` mira `/handlers/`)
/// necesita colocar el testigo dentro de la carpeta que la dispara.
fn testigos(regla: &str) -> Vec<PathBuf> {
    let mut rutas = Vec::new();
    let mut pendientes = vec![fixtures().join(regla)];
    while let Some(dir) = pendientes.pop() {
        let Ok(entradas) = std::fs::read_dir(&dir) else { continue };
        for e in entradas.flatten() {
            let p = e.path();
            if p.is_dir() { pendientes.push(p); } else { rutas.push(p); }
        }
    }
    rutas.sort();
    rutas
}

/// Hallazgos de esta regla en el testigo (los de otras reglas no cuentan: un testigo es de una).
fn analizar(ruta: &Path, regla: &str) -> Result<usize, Box<dyn Error>> {
    let raiz = fixtures();
    let rel = ruta.strip_prefix(&raiz)?.to_string_lossy().replace('\\', "/");
    Ok(hallazgos_de(&[rel], regla))
}

/// Hallazgos de una regla sobre varios archivos analizados juntos.
fn hallazgos_de(rutas: &[String], regla: &str) -> usize {
    let raiz = fixtures();
    let archivos: Vec<Descubierto> = rutas.iter().map(|rel| Descubierto {
        ruta: rel.clone(),
        absoluta: raiz.join(rel),
        bytes: std::fs::metadata(raiz.join(rel)).map(|m| m.len()).unwrap_or(0),
    }).collect();
    motor::correr(&raiz, archivos, true).hallazgos.iter().filter(|h| h.regla == regla).count()
}

/// Reglas cuyo testigo se mide con la carpeta entera, como corre en producción.
///
/// [por que juntas] Una clase definida en `malo.css` y consumida en `bueno.tsx` solo se puede juzgar
/// viendo los dos: analizarlas por separado mediría un escenario que nunca ocurre. Las que no
/// necesitan el árbol (`higiene-cargo`, `directorio-abarrotado`) se quedan fuera: no tienen testigo.
fn se_mide_por_carpeta(regla: &str) -> bool {
    sentinela_core::reglas::DE_ARBOL.contains(&regla)
        && matches!(regla,
            "css-var-indefinida" | "css-inline-prohibido" | "css-valor-hardcoded"
            | "css-clase-huerfana" | "css-token-duplicado" | "css-especificacion-diseno-local" | "import-circular"
            | "ui-primitiva-cruda" | "ui-primitiva-duplicada" | "tauri-seguridad" | "archivo-truncado")
}

/// Los testigos de una carpeta (`malo`/`bueno`), como rutas relativas a `fixtures/`.
fn relativa_de_carpeta(testigos: &[PathBuf], carpeta: &str) -> Vec<String> {
    testigos.iter()
        .filter(|t| t.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(carpeta)))
        .filter_map(|t| t.strip_prefix(fixtures()).ok())
        .map(|t| t.to_string_lossy().replace('\\', "/"))
        .collect()
}

/// Qué espera un testigo: `malo*` dispara, `bueno*` no.
///
/// [por que también cuenta el directorio] Algunas reglas dependen del nombre del archivo
/// (`mixed-barrel-logic` solo mira `index.*`), así que el testigo vive en `malo/index.ts`.
fn espera_hallazgo(ruta: &Path) -> Option<bool> {
    let nombre = ruta.file_name()?.to_str()?;
    if nombre.starts_with("malo") { return Some(true); }
    if nombre.starts_with("bueno") { return Some(false); }
    // El testigo puede vivir anidado (`bueno/componentes/Boton.tsx`, SG-54): manda el
    // ancestro malo/bueno más cercano, no solo el padre directo.
    let mut dir = ruta.parent();
    while let Some(d) = dir {
        let seg = d.file_name()?.to_str()?;
        if seg == "malo" { return Some(true); }
        if seg == "bueno" { return Some(false); }
        dir = d.parent();
    }
    None
}

#[test]
fn cada_regla_tiene_testigos_y_se_comportan() -> Result<(), Box<dyn Error>> {
    let mut sin_testigos: Vec<&str> = Vec::new();
    let mut fallos: Vec<String> = Vec::new();

    // `TODAS` más las de árbol: sin las segundas, una regla de árbol nueva no mediría nada.
    let nombres: Vec<&str> = TODAS.iter().map(|r| r.nombre())
        .chain(sentinela_core::reglas::DE_ARBOL.iter().copied())
        .collect();
    for nombre in nombres {
        // Las que solo existen por árbol no se pueden probar con un archivo suelto.
        if matches!(nombre, "directorio-abarrotado" | "higiene-cargo" | "api-endpoint-faltante" | "codigo-duplicado-workspace") {
            continue;
        }
        let testigos = testigos(nombre);
        if testigos.is_empty() {
            sin_testigos.push(nombre);
            continue;
        }
        // Una regla de árbol se mide con su carpeta entera; el resto, archivo a archivo.
        if se_mide_por_carpeta(nombre) {
            for (carpeta, espera) in [("malo", true), ("bueno", false)] {
                let rutas = relativa_de_carpeta(&testigos, carpeta);
                if rutas.is_empty() { continue; }
                let encontrados = hallazgos_de(&rutas, nombre);
                if (encontrados > 0) != espera {
                    fallos.push(format!(
                        "{nombre}: la carpeta {carpeta} debía {} y dio {encontrados} hallazgos",
                        if espera { "disparar" } else { "callar" }
                    ));
                }
            }
            continue;
        }
        for ruta in &testigos {
            let Some(espera) = espera_hallazgo(ruta) else { continue };
            let encontrados = analizar(ruta, nombre)?;
            let dispara = encontrados > 0;
            if dispara != espera {
                let archivo = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                fallos.push(format!(
                    "{nombre}: {archivo} debía {} y dio {encontrados} hallazgos",
                    if espera { "disparar" } else { "callar" }
                ));
            }
        }
    }

    assert!(sin_testigos.is_empty(), "reglas sin testigos: {sin_testigos:?}");
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
    Ok(())
}

#[test]
fn ningun_testigo_queda_sin_nombre_valido() -> Result<(), Box<dyn Error>> {
    let mut sueltos: Vec<String> = Vec::new();
    for dir in std::fs::read_dir(fixtures())?.flatten() {
        for ruta in testigos(&dir.file_name().to_string_lossy()) {
            if espera_hallazgo(&ruta).is_none() {
                sueltos.push(ruta.to_string_lossy().into_owned());
            }
        }
    }
    assert!(sueltos.is_empty(), "testigos sin prefijo malo/bueno: {sueltos:?}");
    Ok(())
}

/// El testigo tiene que acabar en un lenguaje fuente; si no, la prueba mide otro lenguaje en
/// silencio (un `.sh` que el motor no conoce nunca dispararía nada).
#[test]
fn los_testigos_son_lenguaje_fuente() -> Result<(), Box<dyn Error>> {
    let mut mal: Vec<String> = Vec::new();
    for dir in std::fs::read_dir(fixtures())?.flatten() {
        // SG-124: tauri-seguridad juzga JSON de configuracion por arbol (DE_ARBOL), no por motor
        // de lenguaje fuente; sus testigos viven en .json a proposito y se miden por carpeta.
        // SG-200: archivo-truncado revisa JSON, Python y Go por arbol: sus testigos no son fuente.
        if dir.file_name().to_string_lossy() == "archivo-truncado" { continue; }
        if dir.file_name().to_string_lossy() == "tauri-seguridad" { continue; }
        for ruta in testigos(&dir.file_name().to_string_lossy()) {
            let lenguaje = Lenguaje::de(&ruta);
            if !lenguaje.es_fuente() {
                mal.push(format!("{}: extensión {lenguaje:?} no es fuente", ruta.display()));
            }
        }
    }
    assert!(mal.is_empty(), "{}", mal.join("\n"));
    Ok(())
}
