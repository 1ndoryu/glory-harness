/*! `codigo-incompleto`: el andamio que se quedó en el código.

[por que mira el original y no `codigo`] Un `// TODO` vive en el comentario que el motor enmascara;
buscarlo en la vista limpia no encontraría nunca ninguno. Se exige el marcador en mayúsculas, que
es la convención universal, para no marcar la palabra española «todo» en prosa.

[por que también `todo!()`] En Rust `todo!()` e `unimplemented!()` son un panic seguro en la
primera llamada: en producción es un fallo diferido, no una promesa. */

use std::sync::LazyLock;

use regex::Regex;

use crate::estructura::Estructura;
use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static MARCADOR: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\b(TODO|FIXME|HACK|XXX)\b"));
static MACRO: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\b(todo|unimplemented)!\s*\("));

pub struct CodigoIncompleto;

impl Regla for CodigoIncompleto {
    fn nombre(&self) -> &'static str { "codigo-incompleto" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`TODO`/`FIXME`/`HACK` o `todo!()` pendiente en producción" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        if let Some(marcador) = MARCADOR.as_ref() {
            for (i, linea) in vista.original.split('\n').enumerate() {
                let ln = i + 1;
                if e.en_test(ln) || !es_comentario(linea, vista.lenguaje) { continue; }
                // El marcador tiene que abrir el comentario (`// TODO: …`). Dentro de prosa
                // (`deja … en TODO (medido)`) la palabra no es una deuda.
                if !abre_comentario_con_marca(linea, marcador) { continue; }
                // Varias marcas en la misma línea es una lista o la explicación de un marcador
                // (`/* válido: TODO:/TODO(/TODO[. */`), no un pendiente: un TODO real va solo.
                if marcador.find_iter(linea).count() > 1 { continue; }
                if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    format!("pendiente sin cerrar: {}", apoyo::recortar(linea, 80))));
            }
        }
        if vista.lenguaje == Lenguaje::Rust {
            salida.extend(marcas_de_macro(ruta, vista, e));
        }
        salida
    }
}

/// Macros `todo!()`/`unimplemented!()` que quedaron en producción (no en pruebas).
fn marcas_de_macro(ruta: &str, vista: &Vista, e: &Estructura) -> Vec<Hallazgo> {
    let Some(macros) = MACRO.as_ref() else { return Vec::new() };
    vista.codigo.split('\n').enumerate()
        .map(|(i, linea)| (i + 1, linea))
        .filter(|(ln, linea)| !e.en_test(*ln) && macros.is_match(linea))
        .filter(|(ln, _)| !apoyo::suprimida(ruta, vista, "codigo-incompleto", *ln))
        .map(|(ln, _)| Hallazgo::nuevo("codigo-incompleto", ruta, ln, "macro de código incompleto en producción"))
        .collect()
}

/// ¿La marca es la primera palabra del texto del comentario?
fn abre_comentario_con_marca(linea: &str, marcador: &Regex) -> bool {
    let t = linea.trim_start();
    let cuerpo = t.trim_start_matches('/').trim_start_matches('*').trim_start_matches('-')
        .trim_start_matches('#').trim_start();
    marcador.find(cuerpo).is_some_and(|m| m.start() == 0)
}

/// Heurística: la línea trae la marca de un comentario en cualquiera de los lenguajes del motor.
/// `#` solo cuenta en Python (en Rust abre atributos `#[…]` y en CSS es un selector).
fn es_comentario(linea: &str, lenguaje: Lenguaje) -> bool {
    let t = linea.trim_start();
    t.starts_with("//") || t.starts_with("/*") || t.starts_with('*') || t.starts_with("--")
        || (lenguaje == Lenguaje::Py && t.starts_with('#'))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        CodigoIncompleto.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Un pendiente va solo; una línea que enumera marcas es documentación, no deuda.
    #[test]
    fn el_pendiente_real_dispara_y_la_lista_de_marcas_calla() {
        assert_eq!(cuenta("// TODO: cerrar el reintento antes de publicar\n"), 1);
        assert_eq!(cuenta("/* Marcador valido TODO:/TODO(/TODO[. */\n"), 0);
        assert_eq!(cuenta("/// resta los dos tal cual deja un cola en TODO (medido).\n"), 0,
            "la palabra dentro de prosa no es una deuda");
        assert_eq!(cuenta("/// factura del **día** y descuenta **IVA**\n"), 0);
    }

    fn cuenta_py(texto: &str) -> usize {
        CodigoIncompleto.analizar("tarea.py", &Vista::nueva(crate::lenguaje::Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_reconoce_el_comentario_con_almohadilla() {
        assert_eq!(cuenta_py("# TODO: cerrar el reintento antes de publicar\n"), 1);
        assert_eq!(cuenta_py("# FIXME: revisar\n"), 1);
        assert_eq!(cuenta_py("# no hay TODO aqui\n"), 0, "la marca debe abrir el comentario");
        assert_eq!(cuenta_py("x = 1  # TODO: al final de una linea de codigo\n"), 0,
            "como en TS, solo cuenta el comentario que abre la linea");
        assert_eq!(cuenta_py("s = '# TODO: dentro de una cadena'\n"), 0);
        assert_eq!(cuenta_py("# TODO: uno\n# TODO: dos\n"), 2);
    }
}
