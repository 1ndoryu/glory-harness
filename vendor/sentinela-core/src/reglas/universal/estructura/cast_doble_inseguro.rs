/*! `cast-doble-inseguro`: `as unknown as T` para saltarse el compilador.

[por que no es un `any` más] Un `as T` puede fallar con razón visible en el diff; `as unknown as T`
es la forma de decir «no compruebes nada» y pasa desapercibido en la revisión. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::vista::Vista;

static DOBLE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"\bas\s+(unknown|any)\s+as\s+[A-Za-z_(]")
});

pub struct CastDobleInseguro;

impl Regla for CastDobleInseguro {
    fn nombre(&self) -> &'static str { "cast-doble-inseguro" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "`as unknown as T` o `as any as T` en código productivo" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(patron) = DOBLE.as_ref() else { return Vec::new() };
        let estructura = vista.estructura(ruta);
        let mut salida = Vec::new();
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            if estructura.en_test(i + 1) { continue; }
            if patron.is_match(linea) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                    "doble cast: valida el valor en vez de saltarte el compilador"));
            }
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hallazgos(texto: &str) -> usize {
        CastDobleInseguro.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    #[test]
    fn el_doble_cast_dispara_y_el_simple_calla() {
        assert_eq!(hallazgos("const x = valor as unknown as Cliente;\n"), 1);
        assert_eq!(hallazgos("const x = valor as any as Cliente;\n"), 1);
        assert_eq!(hallazgos("const x = valor as Cliente;\n"), 0);
        assert_eq!(hallazgos("const x = valor as unknown;\n"), 0);
    }
}
