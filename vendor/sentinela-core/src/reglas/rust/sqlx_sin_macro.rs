/*! `sqlx-query-sin-macro-rs`: `sqlx::query("…")` en vez de la macro verificada.

[por que] `sqlx::query!` comprueba la consulta contra la base en tiempo de compilación; la versión
sin macro solo falla en ejecución, y un `SELECT` con una columna renombrada se descubre en
producción. No aplica a consultas dinámicas de verdad, donde la macro no puede: ésas van con
`sentinela-ok` y su motivo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static SIN_MACRO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\bsqlx::query(_as|_scalar|_one)?\s*\(")
});

pub struct SqlxSinMacro;

impl Regla for SqlxSinMacro {
    fn nombre(&self) -> &'static str { "sqlx-query-sin-macro-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`sqlx::query(…)` sin la macro que verifica en compilación" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(patron) = SIN_MACRO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        vista.codigo.split('\n').enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if apoyo::es_definicion_de_patron(l) { return false; }
                !e.en_test(ln) && patron.is_match(l) && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "usa `sqlx::query!` para que la consulta se verifique al compilar"))
            .collect()
    }
}
