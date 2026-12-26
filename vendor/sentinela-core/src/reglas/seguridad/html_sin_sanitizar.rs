/*! `html-sin-sanitizar`: HTML construido con datos que no se sanitizan.

[por que no toda plantilla] Asignar `innerHTML` con un literal es estático y seguro; con una
variable abre XSS. Se marca solo cuando el valor inyectado no es un literal de cadena. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static ASIGNACION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(innerHTML|outerHTML|insertAdjacentHTML)\s*(=|\()")
});
/// [por que solo la escritura explícita] `{{ … }}` no identifica HTML: en JSX es un objeto de props
/// y en Rust es una llave escapada de `format!` (`'%{{http_code}}'`). Sin una marca que diga «esto
/// es HTML», el hallazgo era falso.
static PELIGROSO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"dangerouslySetInnerHTML")
});
/// Una función que escapa antes de inyectar: `esc(…)`, `escapeHtml(…)`, `DOMPurify.sanitize(…)`.
static SANEA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(esc|escape|escapeHtml|sanitize|DOMPurify|encodeURIComponent|textContent)\b")
});

pub struct HtmlSinSanitizar;

impl Regla for HtmlSinSanitizar {
    fn nombre(&self) -> &'static str { "html-sin-sanitizar" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "HTML inyectado con datos sin sanitizar" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(asignacion), Some(peligroso)) = (ASIGNACION.as_ref(), PELIGROSO.as_ref()) else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        // La llamada a `esc(…)` vive dentro de una plantilla de cadena, y `codigo` la tiene en
        // blanco: la búsqueda del escape se hace sobre la vista con cadenas.
        let lineas: Vec<&str> = vista.con_cadenas.split('\n').collect();
        let codigo: Vec<&str> = vista.codigo.split('\n').collect();
        lineas.iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if apoyo::es_definicion_de_patron(l) { return false; }
                if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) { return false; }
                let en_codigo = codigo.get(*i).copied().unwrap_or("");
                if !(asignacion.is_match(en_codigo) || peligroso.is_match(l)) { return false; }
                if !es_dinamica(l, peligroso) { return false; }
                // El valor escapa en la misma línea o al construir la plantilla cerca (antes o después).
                // Casos reales: `b` u `opts` se arman con `esc()` unas líneas antes y `html` se
                // acumula desde el principio de la función; mirar solo 8 líneas después los marcaba.
                let desde = i.saturating_sub(12);
                let hasta = (i + 21).min(lineas.len());
                !sanea(&lineas[desde..hasta])
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "HTML con datos sin sanitizar; escapa o usa un constructor seguro"))
            .collect()
    }
}

/// ¿Alguna de las líneas de la expresión pasa el valor por una función de escape?
fn sanea(lineas: &[&str]) -> bool {
    lineas.iter().any(|l| SANEA.as_ref().is_some_and(|r| r.is_match(l)))
}

/// ¿El valor inyectado es dinámico? Un literal de cadena a la derecha del `=` es estático y seguro.
fn es_dinamica(linea: &str, peligroso: &Regex) -> bool {
    match linea.split_once('=') {
        Some((_, derecha)) => {
            let d = derecha.trim_start();
            !(d.starts_with('"') || d.starts_with('\'') || d.starts_with('`'))
        }
        None => peligroso.is_match(linea),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuenta(texto: &str) -> usize {
        HtmlSinSanitizar.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// El valor que pasa por `esc(…)` no se marca; el crudo sí. `{{ … }}` no es HTML.
    #[test]
    fn el_innerhtml_escapado_calla_y_el_crudo_dispara() {
        assert_eq!(cuenta("el.innerHTML = esc(dato);\n"), 0);
        assert_eq!(cuenta("el.innerHTML = DOMPurify.sanitize(dato);\n"), 0);
        assert_eq!(cuenta("el.innerHTML = dato;\n"), 1);
        assert_eq!(cuenta("const props = {{ a: 1 }};\n"), 0);
    }

    /// La plantilla armada antes con `esc()` y asignada después no se marca.
    #[test]
    fn la_plantilla_escapada_antes_calla() {
        let texto = "const b = [esc(r.familia), esc(r.formato)];\nconst html = b.join('');\n$('refBadges').innerHTML = html;\n";
        assert_eq!(cuenta(texto), 0);
        let crudo = "const b = [r.familia, r.formato];\nconst html = b.join('');\n$('refBadges').innerHTML = html;\n";
        assert_eq!(cuenta(crudo), 1);
    }
}

