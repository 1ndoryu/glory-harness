/*! `import-circular`: dos o más módulos que se importan en ciclo.

[por que por árbol] Un archivo suelto no tiene ciclo: el ciclo existe entre archivos. La regla se
ejecuta una vez con la raíz y las rutas, como las de CSS.

[por que se reporta una vez por ciclo] Diez líneas por un ciclo de dos archivos llenan la salida sin
información nueva; el mensaje nombra el ciclo completo y se sitúa en el primero por orden.
 */

use std::collections::{BTreeMap, BTreeSet};

use crate::hallazgo::Hallazgo;

pub struct ImportCircular;

impl ImportCircular {
    pub fn nombre(&self) -> &'static str { "import-circular" }
    pub fn descripcion(&self) -> &'static str { "Ciclo de imports entre módulos del proyecto" }

    /// Hallazgos de ciclos sobre el conjunto de `rutas` (relativas a `raiz`).
    pub fn hallazgos(raiz: &std::path::Path, rutas: &[String]) -> Vec<Hallazgo> {
        let grafo = grafo(raiz, rutas);
        let mut vistos: BTreeSet<String> = BTreeSet::new();
        let mut salida = Vec::new();
        for inicio in grafo.keys() {
            let Some(ciclo) = ciclo_desde(&grafo, inicio) else { continue };
            let mut miembros: Vec<&String> = ciclo.iter().collect();
            miembros.sort();
            let clave = miembros.iter().map(|m| m.as_str()).collect::<Vec<_>>().join("|");
            if !vistos.insert(clave) { continue; }
            let mut ruta = ciclo.clone();
            ruta.push(ciclo[0].clone());
            salida.push(Hallazgo::nuevo(
                "import-circular",
                &ciclo[0],
                1,
                format!("ciclo de imports: {}", ruta.join(" → ")),
            ));
        }
        salida
    }
}

/// Grafo archivo → archivos internos que importa, limitado a `rutas`.
fn grafo(raiz: &std::path::Path, rutas: &[String]) -> BTreeMap<String, Vec<String>> {
    let conocidas: BTreeSet<&String> = rutas.iter().collect();
    let mut salida: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for ruta in rutas {
        let texto = match std::fs::read_to_string(unir(raiz, ruta)) { Ok(t) => t, Err(_) => continue };
        let mut destino = Vec::new();
        for spec in especificadores(&texto) {
            if let Some(resuelto) = resolver(ruta, &spec, &conocidas) {
                if !destino.contains(&resuelto) { destino.push(resuelto); }
            }
        }
        salida.insert(ruta.clone(), destino);
    }
    salida
}

/// Une la ruta relativa a la base descartando componentes que se escapan (`..`).
fn unir(base: &std::path::Path, relativa: &str) -> std::path::PathBuf {
    let mut salida = base.to_path_buf();
    for parte in relativa.split('/') {
        if parte.is_empty() || parte == "." || parte == ".." { continue; }
        salida.push(parte);
    }
    salida
}

/// Cadenas de los `from "./x"` / `import "./x"` de TS/JS.
fn especificadores(texto: &str) -> Vec<String> {
    let mut salida = Vec::new();
    for trozo in texto.split("from ").skip(1) {
        if let Some(spec) = comilla_inicial(trozo) { salida.push(spec); }
    }
    for trozo in texto.split("import ").skip(1) {
        if let Some(spec) = comilla_inicial(trozo) { salida.push(spec); }
    }
    salida
}

fn comilla_inicial(trozo: &str) -> Option<String> {
    let t = trozo.trim_start();
    let c = t.chars().next()?;
    if c != '"' && c != '\'' { return None; }
    let resto = t.get(1..)?;
    let fin = resto.find(c)?;
    Some(resto.get(..fin)?.to_owned())
}

/// Resuelve un import relativo a una ruta del conjunto (con las extensiones habituales).
fn resolver(desde: &str, spec: &str, conocidas: &BTreeSet<&String>) -> Option<String> {
    if !spec.starts_with('.') { return None; }
    let dir = desde.rsplit_once('/').map_or("", |(d, _)| d);
    let mut partes: Vec<&str> = Vec::new();
    for parte in dir.split('/').filter(|p| !p.is_empty()) { partes.push(parte); }
    for parte in spec.split('/') {
        match parte {
            "." | "" => {}
            ".." => { partes.pop(); }
            otra => partes.push(otra),
        }
    }
    let base = partes.join("/");
    let candidatos = [
        base.clone(), format!("{base}.ts"), format!("{base}.tsx"),
        format!("{base}.js"), format!("{base}.jsx"), format!("{base}/index.ts"),
        format!("{base}/index.tsx"),
    ];
    candidatos.into_iter().find(|c| conocidas.contains(c))
}

/// Un ciclo que empieza en `inicio`, si lo hay. Devuelve los miembros en orden.
fn ciclo_desde(grafo: &BTreeMap<String, Vec<String>>, inicio: &str) -> Option<Vec<String>> {
    let mut camino: Vec<String> = Vec::new();
    if busca(grafo, inicio, inicio, &mut camino, &mut BTreeSet::new()) { Some(camino) } else { None }
}

fn busca(
    grafo: &BTreeMap<String, Vec<String>>,
    actual: &str,
    objetivo: &str,
    camino: &mut Vec<String>,
    visitados: &mut BTreeSet<String>,
) -> bool {
    if !visitados.insert(actual.to_owned()) { return false; }
    camino.push(actual.to_owned());
    if let Some(siguientes) = grafo.get(actual) {
        for siguiente in siguientes {
            if siguiente == objetivo { return true; }
            if busca(grafo, siguiente, objetivo, camino, visitados) { return true; }
        }
    }
    camino.pop();
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn caja(nombre: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinela-ciclo-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[test]
    fn dos_archivos_que_se_importan_son_un_ciclo() {
        let dir = caja("si");
        let _ = std::fs::write(dir.join("a.ts"), "import { b } from \"./b\";\nexport const a = b;\n");
        let _ = std::fs::write(dir.join("b.ts"), "import { a } from \"./a\";\nexport const b = a;\n");
        let rutas = vec!["a.ts".to_owned(), "b.ts".to_owned()];
        let hallazgos = ImportCircular::hallazgos(&dir, &rutas);
        assert_eq!(hallazgos.len(), 1, "un ciclo de dos se reporta una vez");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_import_de_una_sola_via_no_es_ciclo() {
        let dir = caja("no");
        let _ = std::fs::write(dir.join("a.ts"), "import { b } from \"./b\";\nexport const a = b;\n");
        let _ = std::fs::write(dir.join("b.ts"), "export const b = 1;\n");
        let rutas = vec!["a.ts".to_owned(), "b.ts".to_owned()];
        assert!(ImportCircular::hallazgos(&dir, &rutas).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
