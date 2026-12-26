/*! `any-explicito`: `any` escrito a mano en código productivo.

[por que es deuda y no estilo] `any` apaga el compilador justo donde había un dato sin tipar; el
error aparece en ejecución, tres capas más arriba. Se exime el código de prueba, que suele
necesitar dobles sin tipo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static ANY: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(:\s*any\b|\bas\s+any\b|<\s*any\s*>|\bany\[\])")
});

pub struct AnyExplicito;

impl Regla for AnyExplicito {
    fn nombre(&self) -> &'static str { "any-explicito" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Tipo `any` declarado a mano" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(any) = ANY.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l) && any.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "`any` desactiva el comprobador; declara el tipo o usa `unknown`"))
            .collect()
    }
}
