/*! `ui-input-numerico-crudo`: `<input type="number">` o `<input type="range">` nativo fuera de las primitivas.

[por que existe] Un campo numérico o un slider hecho a mano con `<input type="number">`/`range`
repite estilos, accesibilidad y teclado que el proyecto ya centralizó en sus primitivas (en lowAn,
`primitivas/campo-numero.ts` y `primitivas/slider.ts`). La regla marca el input nativo en TS/JS
(JSX, plantillas y objetos `h('input', { type: … })`) y en HTML, fuera de las carpetas donde la
primitiva vive por definición: `primitivas/`, `primitives/`, `components/ui/`, `componentes/ui/`
y `sistema-os/`.

[por que también HTML] El motor no analiza `.html` por archivo (no es lenguaje fuente), así que la
regla tiene una pasada de árbol que lee los `.html` con `descubrir_html` en la pasada completa y
solo los tocados en la parcial. */

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::descubrir;
use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub const REGLA: &str = "ui-input-numerico-crudo";

/// Segmentos de ruta donde el input nativo sí puede vivir: las primitivas y el sistema de diseño.
const CARPETAS_PRIMITIVA: &[&str] = &["primitivas", "primitives", "sistema-os"];
/// Prefijos de dos segmentos de una carpeta de componentes base (`components/ui/…`).
const PREFIJOS_UI: &[&str] = &["components/ui/", "componentes/ui/"];

static ETIQUETA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?s)<input\b[^>]{0,400}?\btype\s*=\s*(?:\{\s*)?["'](number|range)["']"#)
});
static OBJETO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?s)["']input["'][^;]{0,300}?\btype\s*:\s*["'](number|range)["']"#)
});
static DOM: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?s)createElement\s*\(\s*["']input["']\s*\).{0,300}?\.type\s*=\s*["'](number|range)["']"#)
});

pub struct InputNumericoCrudo;

impl Regla for InputNumericoCrudo {
    fn nombre(&self) -> &'static str { REGLA }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str {
        "`<input type=number|range>` nativo fuera de las primitivas del proyecto"
    }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if es_primitiva(ruta) { return Vec::new(); }
        let e = vista.estructura(ruta);
        marcas(vista).into_iter()
            .filter(|(linea, _)| !e.en_test(*linea) && !apoyo::suprimida(ruta, vista, REGLA, *linea))
            .map(|(linea, tipo)| Hallazgo::nuevo(REGLA, ruta, linea, mensaje(&tipo)))
            .collect()
    }
}

/// Marcas de input nativo en la vista: línea y tipo (`number`/`range`), ordenadas y sin repetir.
///
/// Pública en el crate para la pasada de árbol de `primitiva_nativa`, que juzga las primitivas
/// exentas con las mismas marcas.
pub(crate) fn marcas(vista: &Vista) -> Vec<(usize, String)> {
    let mut marcas: Vec<(usize, String)> = Vec::new();
    for re in [ETIQUETA.as_ref(), OBJETO.as_ref(), DOM.as_ref()].into_iter().flatten() {
        for c in re.captures_iter(&vista.con_cadenas) {
            let (Some(todo), Some(tipo)) = (c.get(0), c.get(1)) else { continue };
            marcas.push((vista.linea_de(todo.start()), tipo.as_str().to_owned()));
        }
    }
    marcas.sort();
    marcas.dedup();
    marcas
}

/// Hallazgos en `.html`: el motor no los analiza por archivo, así que se leen aquí.
pub fn hallazgos_html(raiz: &Path, rutas: &[String], completa: bool) -> Vec<Hallazgo> {
    let Some(re) = ETIQUETA.as_ref() else { return Vec::new() };
    let Ok(base) = raiz.canonicalize() else { return Vec::new() };
    let candidatos: Vec<String> = if completa {
        descubrir::descubrir_html(raiz).into_iter().map(|d| d.ruta).collect()
    } else {
        rutas.iter().filter(|r| r.ends_with(".html") || r.ends_with(".htm")).cloned().collect()
    };
    let mut salida = Vec::new();
    for ruta in candidatos {
        if es_primitiva(&ruta) { continue; }
        let Ok(absoluta) = base.join(&ruta).canonicalize() else { continue };
        if !absoluta.starts_with(&base) { continue; }
        let Ok(texto) = std::fs::read_to_string(&absoluta) else { continue };
        let limpio = sin_comentarios(&texto);
        for c in re.captures_iter(&limpio) {
            let (Some(todo), Some(tipo)) = (c.get(0), c.get(1)) else { continue };
            let linea = limpio[..todo.start()].matches('\n').count() + 1;
            salida.push(Hallazgo::nuevo(REGLA, &ruta, linea, mensaje(tipo.as_str())));
        }
    }
    salida
}

/// Mensaje con la receta de la primitiva que corresponde al tipo.
fn mensaje(tipo: &str) -> String {
    let receta = if tipo == "number" { "primitivas/campo-numero.ts" } else { "primitivas/slider.ts" };
    format!("`<input type=\"{tipo}\">` crudo fuera de las primitivas: usa `{receta}` en vez de repetir el input nativo")
}

/// ¿La ruta vive donde la primitiva sí puede estar (primitivas, components/ui, sistema-os)?
pub(crate) fn es_primitiva(ruta: &str) -> bool {
    let baja = ruta.replace('\\', "/").to_ascii_lowercase();
    if PREFIJOS_UI.iter().any(|p| baja.contains(p)) { return true; }
    baja.split('/').any(|seg| CARPETAS_PRIMITIVA.contains(&seg))
}

/// Blanco de comentarios HTML conservando los saltos de línea (la línea del hallazgo no se mueve).
fn sin_comentarios(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut resto = texto;
    while let Some(ini) = resto.find("<!--") {
        salida.push_str(&resto[..ini]);
        let tras = &resto[ini..];
        let fin = tras.find("-->").map(|f| f + 3).unwrap_or(tras.len());
        salida.extend(tras[..fin].chars().map(|c| if c == '\n' { '\n' } else { ' ' }));
        resto = &tras[fin..];
    }
    salida.push_str(resto);
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    fn hallazgos(ruta: &str, texto: &str) -> Vec<Hallazgo> {
        let vista = Vista::nueva(Lenguaje::de(Path::new(ruta)), texto.to_owned());
        InputNumericoCrudo.analizar(ruta, &vista)
    }

    /// El input nativo fuera de las primitivas salta en objeto, JSX y DOM.
    #[test]
    fn el_input_nativo_fuera_de_primitivas_salta() {
        let objeto = "const i = h('input', { type: 'number', value: '0' });";
        assert_eq!(hallazgos("interfaz/src/ui/properties.ts", objeto).len(), 1);
        let rango = "const i = h('input', { type: 'range', min: '0' });";
        assert_eq!(hallazgos("interfaz/src/ui/properties.ts", rango).len(), 1);
        let jsx = "export const A = () => <input type=\"number\" />;";
        assert_eq!(hallazgos("interfaz/src/ui/vista.tsx", jsx).len(), 1);
        let dom = "const i = document.createElement('input');\ni.type = 'range';";
        assert_eq!(hallazgos("interfaz/src/ui/dom.ts", dom).len(), 1);
    }

    /// Las primitivas, el sistema de diseño, los tests y otros tipos callan.
    #[test]
    fn las_primitivas_y_lo_que_no_es_input_callan() {
        let rango = "const i = h('input', { type: 'range' });";
        assert!(hallazgos("interfaz/src/ui/primitivas/slider.ts", rango).is_empty());
        assert!(hallazgos("frontend/src/components/ui/slider.ts", rango).is_empty());
        assert!(hallazgos("interfaz/src/sistema-os/panel.ts", rango).is_empty());
        assert!(hallazgos("interfaz/src/ui/properties.test.ts", rango).is_empty());
        let texto = "const i = h('input', { type: 'text' });";
        assert!(hallazgos("interfaz/src/ui/properties.ts", texto).is_empty());
    }

    /// El HTML también salta y el comentario HTML calla sin mover la línea.
    #[test]
    fn el_html_tambien_salta_y_el_comentario_calla() {
        let Some(re) = ETIQUETA.as_ref() else { return };
        assert!(re.is_match("<input class=\"x\" type=\"number\">"));
        assert!(!re.is_match("<input type=\"text\">"));
        let limpio = sin_comentarios("<!-- <input type=\"number\"> -->\n<input type=\"range\">");
        assert_eq!(re.captures_iter(&limpio).count(), 1);
        assert_eq!(limpio.matches('\n').count(), 1);
    }
}
