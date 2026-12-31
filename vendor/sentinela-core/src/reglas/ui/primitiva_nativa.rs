/*! `ui-input-numerico-crudo` en las primitivas: el input nativo exento que el CSS no estiliza.

[por que existe] La regla exime `primitivas/`, `primitives/`, `components/ui/`,
`componentes/ui/` y `sistema-os/` porque ahí el `<input type="range|number">` nativo es la
primitiva misma, pero la exención supone que el proyecto le da el aspecto del sistema: la
plantilla de `plugin-base` estiliza `input[type='range'] { accent-color: var(--texto) }` y lowAn
`.slider input[type='range']`. Cuando la primitiva envuelve el input pelado y ninguna hoja del
proyecto ni de la base declarada lo estiliza (ni sus pulgares `::-webkit-slider-thumb` /
`::-moz-range-thumb`), el control sale con el aspecto del navegador —el range azul nativo que vio
SV-48 en `separador-vst`— y el gate quedaba verde.

[por que en la pasada de árbol] Solo se paga cuando hay una primitiva con input nativo en las
rutas de la pasada: primero se leen esas primitivas y, si ninguna lo tiene, no se toca el resto
del disco. Con una sola, se recorren las hojas `.css` del árbol y de la base hermana declarada
hasta el tope, en orden estable. */

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use ignore::{DirEntry, WalkBuilder};
use regex::Regex;

use crate::descubrir;
use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::reglas::apoyo;
use crate::reglas::css::proveedores;
use crate::reglas::ui::input_numerico_crudo::{es_primitiva, marcas, REGLA};
use crate::vista::Vista;

/// Tope de hojas `.css` que se leen en una pasada.
const TOPE_CSS: usize = 200;
/// Profundidad máxima del recorrido de hojas `.css`.
const PROFUNDIDAD_CSS: usize = 8;

/// Selector que estiliza un input nativo de número/rango, sus pulgares o su acento.
static ESTILO_NATIVO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(
        r#"(?i)input\s*\[[^\]\n]{0,80}?type\s*[~|^$*]?=\s*['"]?(?:range|number)|::-webkit-slider-thumb|::-moz-range-thumb|::-webkit-slider-runnable-track|::-moz-range-track|accent-color\s*:"#,
    )
});

/// Hallazgos en primitivas con input nativo que ningún CSS del proyecto (ni de su base) estiliza.
pub fn hallazgos(raiz: &Path, rutas: &[String], _completa: bool) -> Vec<Hallazgo> {
    let Ok(base) = raiz.canonicalize() else { return Vec::new() };
    let con_nativo = primitivas_con_nativo(&base, rutas);
    if con_nativo.is_empty() || css_estiliza_nativo(raiz, &base) { return Vec::new(); }
    let mut salida = Vec::new();
    for p in con_nativo {
        for (linea, tipo) in p.marcas {
            if apoyo::suprimida(&p.ruta, &p.vista, REGLA, linea) { continue; }
            salida.push(Hallazgo::nuevo(REGLA, &p.ruta, linea, mensaje_primitiva(&tipo)));
        }
    }
    salida
}

/// Primitiva de la pasada con input nativo: ruta, vista y marcas.
struct PrimitivaNativa {
    ruta: String,
    vista: Vista,
    marcas: Vec<(usize, String)>,
}

/// Primitivas TS/JS de la pasada que contienen un input nativo.
fn primitivas_con_nativo(base: &Path, rutas: &[String]) -> Vec<PrimitivaNativa> {
    let mut salida = Vec::new();
    for ruta in rutas {
        if !es_primitiva(ruta) || !es_fuente_ui(ruta) { continue; }
        let Ok(absoluta) = base.join(ruta).canonicalize() else { continue };
        if !absoluta.starts_with(base) { continue; }
        let Ok(texto) = std::fs::read_to_string(&absoluta) else { continue };
        let vista = Vista::nueva(Lenguaje::de(Path::new(ruta)), texto);
        let marcas = marcas(&vista);
        if !marcas.is_empty() { salida.push(PrimitivaNativa { ruta: ruta.clone(), vista, marcas }); }
    }
    salida
}

/// ¿La ruta es TS/JS? Las primitivas de UI viven ahí; Rust o CSS no traen `<input>`.
fn es_fuente_ui(ruta: &str) -> bool {
    matches!(Lenguaje::de(Path::new(ruta)), Lenguaje::Ts | Lenguaje::Js)
}

/// ¿Alguna hoja `.css` del árbol o de la base hermana declarada estiliza el input nativo?
fn css_estiliza_nativo(raiz: &Path, base: &Path) -> bool {
    let Some(re) = ESTILO_NATIVO.as_ref() else { return true };
    let mut dirs: Vec<PathBuf> = vec![base.to_path_buf()];
    dirs.extend(proveedores::dirs(raiz));
    dirs.iter().any(|dir| {
        hojas_css(dir).iter().any(|hoja| {
            std::fs::read_to_string(hoja).is_ok_and(|texto| re.is_match(&texto))
        })
    })
}

/// Hojas `.css` del árbol hasta `TOPE_CSS`, sin dependencias, builds ni carpetas ocultas.
fn hojas_css(dir: &Path) -> Vec<PathBuf> {
    let mut salida = Vec::new();
    let recorrido = WalkBuilder::new(dir)
        .max_depth(Some(PROFUNDIDAD_CSS))
        .filter_entry(|e| !carpeta_tecnica(e))
        .build();
    for entrada in recorrido.flatten() {
        if salida.len() >= TOPE_CSS { break; }
        if !entrada.file_type().is_some_and(|t| t.is_file()) { continue; }
        let nombre = entrada.file_name().to_string_lossy();
        if nombre.ends_with(".css") && !nombre.contains(".min.") {
            salida.push(entrada.path().to_path_buf());
        }
    }
    salida
}

/// ¿La entrada del recorrido es una carpeta que no es código propio?
fn carpeta_tecnica(e: &DirEntry) -> bool {
    let nombre = e.file_name().to_string_lossy();
    e.file_type().is_some_and(|t| t.is_dir()) && descubrir::dir_tecnico(&nombre)
}

/// Mensaje con la salida: darle el estilo del sistema a la primitiva o delegar en el componente.
fn mensaje_primitiva(tipo: &str) -> String {
    format!("`<input type=\"{tipo}\">` nativo en una primitiva pero ningún CSS estiliza `input[type={tipo}]`: saldrá con el aspecto del navegador; dale el estilo del sistema (tokens/`accent-color`) o delega en el componente del sistema")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Árbol temporal con los archivos dados (ruta relativa y texto).
    fn arbol(nombre: &str, archivos: &[(&str, &str)]) -> PathBuf {
        let raiz = std::env::temp_dir().join(format!("sentinela-primitiva-nativa-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        for (ruta, texto) in archivos {
            let destino = raiz.join(ruta);
            if let Some(padre) = destino.parent() { let _ = std::fs::create_dir_all(padre); }
            let _ = std::fs::write(&destino, texto);
        }
        raiz
    }

    /// Primitiva con range nativo y CSS que no lo estiliza: salta, como el SV-48 de separador-vst.
    #[test]
    fn la_primitiva_sin_css_estilizado_salta() {
        let raiz = arbol("crudo", &[
            ("interfaz/src/primitivas/Deslizador.tsx", "export const D = () => <input type=\"range\" />;\n"),
            ("interfaz/src/obra.css", ".volumen { width: 100%; }\n"),
        ]);
        let rutas = vec!["interfaz/src/primitivas/Deslizador.tsx".to_owned()];
        let hallazgos = hallazgos(&raiz, &rutas, true);
        assert_eq!(hallazgos.len(), 1, "{hallazgos:?}");
        assert!(hallazgos[0].mensaje.contains("aspecto del navegador"), "{}", hallazgos[0].mensaje);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Con `input[type='range']` o un pulgar estilizado en el proyecto o en la base declarada, calla.
    #[test]
    fn el_css_que_estiliza_el_nativo_calla() {
        let propio = arbol("propio", &[
            ("interfaz/src/primitivas/slider.ts", "export const s = () => h('input', { type: 'range' });\n"),
            ("interfaz/estilo.css", "input[type='range'] { accent-color: var(--texto); }\n"),
        ]);
        let rutas = vec!["interfaz/src/primitivas/slider.ts".to_owned()];
        assert!(hallazgos(&propio, &rutas, true).is_empty());
        let _ = std::fs::remove_dir_all(&propio);
        let base = arbol("base", &[
            ("p/interfaz/src/primitivas/campo.ts", "export const c = () => h('input', { type: 'number' });\n"),
            ("p/interfaz/tsconfig.json", "{ \"include\": [\"../../base/interfaz/src\"] }\n"),
            ("base/interfaz/src/estilos.css", "::-webkit-slider-thumb { background: var(--tinta); }\n"),
        ]);
        let rutas = vec!["p/interfaz/src/primitivas/campo.ts".to_owned()];
        assert!(hallazgos(&base.join("p"), &rutas, true).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Fuera de las primitivas decide la regla por archivo; la supresión auditable calla aquí.
    #[test]
    fn fuera_de_primitivas_y_suprimido_calla() {
        let raiz = arbol("fuera", &[
            ("interfaz/src/piezas/Panel.tsx", "export const P = () => <input type=\"range\" />;\n"),
            ("interfaz/src/primitivas/Deslizador.tsx",
             "// sentinela-ok(ui-input-numerico-crudo): range del sistema con estilo propio en JS\nexport const D = () => <input type=\"range\" />;\n"),
        ]);
        assert!(hallazgos(&raiz, &["interfaz/src/piezas/Panel.tsx".to_owned()], true).is_empty());
        assert!(hallazgos(&raiz, &["interfaz/src/primitivas/Deslizador.tsx".to_owned()], true).is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
