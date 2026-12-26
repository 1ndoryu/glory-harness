/*! `panico-en-produccion-rs`: un panic como control de flujo en producción.

[por que] `.unwrap()`/`.expect()`/ `panic!`/`unreachable!` ante un dato inesperado
derriban el proceso en vez de devolver el error al llamante, que es el único que puede
decidir. `todo!`/`unimplemented!` ya los cubre `codigo-incompleto`; aquí van los panic
«de verdad». Solo `sentinela-ok(panico-en-produccion-rs): <motivo>` exime un invariante
realmente infalible, y queda en el resumen del close. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static PANICO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(unwrap|expect)\s*\(|\b(panic|unreachable)!\s*\(")
});

pub struct PanicoEnProduccion;

impl Regla for PanicoEnProduccion {
    fn nombre(&self) -> &'static str { "panico-en-produccion-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`.unwrap()`/`.expect()`/`panic!` en producción" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(panico) = PANICO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l) && panico.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "panic como control de flujo: devuelve el error con `?` o Documenta el invariante con sentinela-ok y su motivo"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        PanicoEnProduccion.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-125: unwrap/expect/panic/unreachable disparan; unwrap_or y el test no.
    #[test]
    fn sg125_el_panico_en_produccion_dispara() {
        assert_eq!(cuenta("fn a() { x.unwrap(); }\n"), 1);
        assert_eq!(cuenta("fn a() { x.expect(\"invariante\"); }\n"), 1);
        assert_eq!(cuenta("fn a() { panic!(\"sin red\"); }\n"), 1);
        assert_eq!(cuenta("fn a() { unreachable!() }\n"), 1);
        assert_eq!(cuenta("fn a() { x.unwrap_or_default(); }\n"), 0);
        assert_eq!(cuenta("#[cfg(test)]\nmod t { fn a() { x.unwrap(); } }\n"), 0);
        assert_eq!(cuenta("fn a() { x.unwrap(); } // sentinela-ok(panico-en-produccion-rs): el invariante es infalible aqui\n"), 0);
    }
}
