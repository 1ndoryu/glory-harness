/*! `api-obsoleta`: sintaxis retirada que el navegador mantiene por compatibilidad.

[por que] `var` ignora el bloque y el `hoisting` esconde el orden real; `.substr(` está marcado
como *legacy* y corta distinto con índice negativo que `slice`. Los dos siguen funcionando, así que
no hay error que los delate: solo la revisión.

Se excluyen los archivos de testigo propios y el código de prueba (`.test.`/`.spec.`), donde el
`var` puede ser deliberado. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static VAR: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"^\s*var\s+[A-Za-z_$]"));
static SUBSTR: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\.substr\s*\("));

pub struct ApiObsoleta;

impl Regla for ApiObsoleta {
    fn nombre(&self) -> &'static str { "api-obsoleta" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "`var` o `.substr(` en código productivo" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(var), Some(substr)) = (VAR.as_ref(), SUBSTR.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        for (i, linea) in apoyo::lineas_codigo(vista).iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) { continue; }
            let mensaje = if var.is_match(linea) {
                "`var` tiene alcance de función y se iza; usa `const` o `let`"
            } else if substr.is_match(linea) {
                "`.substr` está retirado y corta distinto con negativos; usa `slice`"
            } else {
                continue;
            };
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln, mensaje));
        }
        salida
    }
}
