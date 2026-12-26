/*! `non-null-assertion-excesivo`: el `!` que apaga el control de nulos.

[por que "excesivo" y no prohibido] Un `!` suelto tras un `find` comprobado es legítimo; la deuda
empieza cuando se repite en el mismo archivo (5 o más), porque ahí ya no se está comprobando nada.
Se cuenta por archivo y se señala el primer exceso, no cada uno. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Límite de `!` no nulos tolerados por archivo productivo.
const TOPE: usize = 5;

/// `algo!.otra` o `algo![0]`: un `!` pegado a un identificador o a un cierre, seguido de acceso.
static AFIRMA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"[)\]a-zA-Z0-9_$]![.\[]")
});

pub struct NonNullAssertion;

impl Regla for NonNullAssertion {
    fn nombre(&self) -> &'static str { "non-null-assertion-excesivo" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Más de 5 afirmaciones no-nulas en un archivo" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(afirma) = AFIRMA.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let usos: Vec<usize> = apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !l.trim_start().starts_with("!") && afirma.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| i + 1)
            .collect();
        if usos.len() <= TOPE { return Vec::new(); }
        // Se informa una vez: repetirlo por línea convertiría un archivo en 40 hallazgos.
        let linea = usos.get(TOPE).copied().unwrap_or(1);
        vec![Hallazgo::nuevo(self.nombre(), ruta, linea,
            format!("{} afirmaciones no-nulas en el archivo; comprueba el valor en vez de afirmarlo", usos.len()))]
    }
}
