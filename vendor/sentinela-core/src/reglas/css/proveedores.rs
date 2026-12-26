/*! Tokens y clases que el CSS compartido declara fuera del árbol: la dirección inversa de `consumidores`.

[por que] Un producto sobre una base de interfaz (Pulso, Gramo y Separador sobre `plugin-base`) escribe
`var(--tinta)` y `class="perilla"`, y ni el token ni la clase están en su árbol: viven en la base, que es
una carpeta hermana. Analizando solo el producto, cada token heredado parecía indefinido y cada clase
heredada, huérfana. Es un falso positivo de contexto, no de detección.

[por que sin configuración nueva] El propio producto ya declara dónde está su base: el `include` y los
`paths` de `tsconfig.json`, el alias y la ruta de `vite.config.*` y el `"file:…"` de `package.json`. Se
leen esos y nada más: la misma fuente que usa `consumidores` para la dirección contraria.

[por que solo lo que se declara] De la base interesan sus declaraciones (tokens y clases) y los usos de
clase de sus componentes; sus valores literales, estilos en línea y supresiones son de su árbol y
generarían hallazgos sobre archivos que este proyecto no gobierna.

[por que acotado] Se leen como mucho `TOPE_CSS` hojas y `TOPE_FUENTES` fuentes por pasada, con la
profundidad de un hermano: una base enorme no puede frenar el gate de cada producto. */

use std::path::{Path, PathBuf};

use crate::descubrir;
use crate::lenguaje::Lenguaje;
use crate::motor::TAMANO_MAXIMO;
use crate::vista::Vista;

use super::consumidores::{self, PROFUNDIDAD, SIN_MANIFIESTOS};
use super::indice::Indice;

/// Tope de hojas CSS que se indexan de la base en una pasada.
const TOPE_CSS: usize = 24;
/// Tope de fuentes de la base que se leen solo para sus usos de clase.
const TOPE_FUENTES: usize = 64;

/// Carpetas de bases hermanas que `raiz` declara usar, ordenadas y sin repetir.
///
/// [por que compartida] El CSS hereda tokens/clases de aquí y las primitivas UI heredan sus
/// dueños: una sola resolución de manifiestos para las dos direcciones (SG-54, Fase 1).
pub fn dirs(raiz: &Path) -> Vec<PathBuf> {
    let Ok(base) = raiz.canonicalize() else { return Vec::new() };
    let mut externos = Vec::new();
    for manifiesto in consumidores::manifiestos(&base) {
        for literal in consumidores::literales_de(&manifiesto) {
            if let Some(dir) = fuera_del_arbol(&manifiesto, &literal, &base) {
                externos.push(dir);
            }
        }
    }
    externos.sort();
    externos.dedup();
    externos
}

/// Suma al índice los tokens y clases de la base que `raiz` declara usar; devuelve los avisos.
pub fn sumar(raiz: &Path, indice: &mut Indice) -> Vec<String> {
    let mut avisos = Vec::new();
    for dir in dirs(raiz) {
        sumar_arbol(&dir, indice, &mut avisos);
    }
    avisos
}

/// ¿La ruta relativa `literal`, declarada en `manifiesto`, resuelve a una carpeta fuera de `base`?
///
/// La invariante es la misma que en `consumidores`, al revés: nada que caiga dentro del árbol propio
/// (eso ya lo analiza la pasada) y nada que sea un antepasado de él (`fs.allow: ['..']` resuelve a la
/// carpeta padre, no a una base: indexarla metería medio disco en el gate).
fn fuera_del_arbol(manifiesto: &Path, literal: &str, base: &Path) -> Option<PathBuf> {
    let dir = manifiesto.parent()?;
    let limpio = literal.trim().trim_start_matches("file:");
    let limpio = limpio.strip_suffix("/*").or_else(|| limpio.strip_suffix('*')).unwrap_or(limpio);
    if !limpio.starts_with('.') || limpio.is_empty() { return None; }
    let Ok(canonico) = dir.join(limpio).canonicalize() else { return None };
    if canonico.starts_with(base) || base.starts_with(&canonico) { return None; }
    canonico.is_dir().then_some(canonico)
}

/// Indexa un directorio externo: primero sus declaraciones CSS y después los usos de sus fuentes.
fn sumar_arbol(dir: &Path, indice: &mut Indice, avisos: &mut Vec<String>) {
    let (css, fuentes) = recorrer(dir);
    for ruta in css.iter().take(TOPE_CSS) {
        anotar_css(ruta, indice, avisos);
    }
    for ruta in fuentes.iter().take(TOPE_FUENTES) {
        anotar_usos(ruta, indice, avisos);
    }
}

/// Hojas CSS y fuentes de `dir`, con la profundidad y las exclusiones de un hermano.
fn recorrer(dir: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut css = Vec::new();
    let mut fuentes = Vec::new();
    buscar(dir, 0, &mut css, &mut fuentes);
    css.sort();
    fuentes.sort();
    (css, fuentes)
}

fn buscar(dir: &Path, nivel: usize, css: &mut Vec<PathBuf>, fuentes: &mut Vec<PathBuf>) {
    if nivel > PROFUNDIDAD { return; }
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    let mut rutas: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    rutas.sort();
    for ruta in rutas {
        let nombre = ruta.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if ruta.is_dir() {
            if nombre.starts_with('.') || SIN_MANIFIESTOS.contains(&nombre) { continue; }
            if descubrir::es_tecnico(&ruta) { continue; }
            buscar(&ruta, nivel + 1, css, fuentes);
            continue;
        }
        match Lenguaje::de(&ruta) {
            Lenguaje::Css => css.push(ruta),
            Lenguaje::Ts | Lenguaje::Js => fuentes.push(ruta),
            _ => {}
        }
    }
}

/// Declaraciones de una hoja externa: tokens y clases, con la ruta real para poder descartar sus hallazgos.
fn anotar_css(ruta: &Path, indice: &mut Indice, avisos: &mut Vec<String>) {
    let Ok(texto) = std::fs::read_to_string(ruta) else {
        avisos.push(format!("{}: base del CSS, no se pudo leer", ruta.display()));
        return;
    };
    if texto.len() as u64 > TAMANO_MAXIMO { return; }
    let vista = Vista::nueva(Lenguaje::Css, texto);
    indice.sumar_declaraciones_css(&ruta.to_string_lossy().replace('\\', "/"), &vista.con_cadenas);
}

/// Usos de clase de una fuente externa: la base también usa sus propias clases.
fn anotar_usos(ruta: &Path, indice: &mut Indice, avisos: &mut Vec<String>) {
    let Ok(texto) = std::fs::read_to_string(ruta) else {
        avisos.push(format!("{}: base del CSS, no se pudo leer", ruta.display()));
        return;
    };
    if texto.len() as u64 > TAMANO_MAXIMO { return; }
    let vista = Vista::nueva(Lenguaje::de(ruta), texto);
    indice.sumar_usos_clase(&vista.con_cadenas);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Árbol temporal: `base/interfaz/src` con su CSS y el producto `p` que la declara.
    fn arbol(nombre: &str, manifiesto: &str, css: &str, fuente: &str) -> PathBuf {
        let padre = std::env::temp_dir().join(format!("sentinela-proveedores-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&padre);
        std::fs::create_dir_all(padre.join("base/interfaz/src")).ok();
        std::fs::create_dir_all(padre.join("p/interfaz/src")).ok();
        std::fs::write(padre.join("base/interfaz/src/estilos.css"), css).ok();
        std::fs::write(padre.join("base/interfaz/src/componente.tsx"), fuente).ok();
        std::fs::write(padre.join("p/interfaz/tsconfig.json"), manifiesto).ok();
        std::fs::write(padre.join("p/interfaz/src/p.css"), ".mio { color: var(--tinta); }\n").ok();
        padre
    }

    /// El token y la clase que la base declara callan en el producto; los propios siguen sin declarar.
    #[test]
    fn la_base_aporta_tokens_y_clases() {
        let padre = arbol(
            "tokens",
            "{ \"include\": [\"../../base/interfaz/src\"] }",
            ":root { --tinta: #000; }\n.perilla { width: 40px; }\n",
            "export const P = () => <div className=\"perilla\" />;\n",
        );
        let mut indice = Indice::default();
        let avisos = sumar(&padre.join("p"), &mut indice);
        assert!(avisos.is_empty(), "{avisos:?}");
        assert!(indice.declarado("--tinta"), "{:?}", indice.tokens.keys().collect::<Vec<_>>());
        assert!(indice.clases.iter().any(|c| c.nombre == "perilla"), "{:?}", indice.clases.len());
        assert!(indice.usadas.contains("perilla"), "{:?}", indice.usadas);
        assert!(!indice.declarado("--mio"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    /// La ruta al padre común no es una base: indexarla metería el área entera en el gate.
    #[test]
    fn la_carpeta_padre_no_es_una_base() {
        let padre = arbol("padre", "{ \"include\": [\"../..\"] }", ":root { --otro: #000; }\n", "");
        let mut indice = Indice::default();
        let _ = sumar(&padre.join("p"), &mut indice);
        assert!(!indice.declarado("--otro"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    /// Un producto sin manifiestos que apunten fuera no añade nada.
    #[test]
    fn sin_manifiestos_no_hay_proveedor() {
        let padre = arbol("sin", "{ \"include\": [\"src\"] }", ":root { --tinta: #000; }\n", "");
        let mut indice = Indice::default();
        let _ = sumar(&padre.join("p"), &mut indice);
        assert!(indice.tokens.is_empty(), "{:?}", indice.tokens.len());
        let _ = std::fs::remove_dir_all(&padre);
    }
}
