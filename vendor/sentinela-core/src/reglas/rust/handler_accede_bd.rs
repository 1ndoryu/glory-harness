/*! `handler-accede-bd-rs`: SQL escrito en el handler HTTP en vez de en el repositorio.

[por que] El handler conoce el contrato HTTP; la consulta pertenece a la capa de datos. Con SQL
dentro del handler, cambiar un índice o un esquema obliga a tocar la ruta, y las pruebas del
contrato arrastran una base. Se marca la llamada directa en archivos de handlers. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static SQL_DIRECTO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\bsqlx::query(_as|_scalar|_one)?[!]?\s*[(&<]")
});

pub struct HandlerAccedeBd;

impl Regla for HandlerAccedeBd {
    fn nombre(&self) -> &'static str { "handler-accede-bd-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "SQL directo dentro de un handler HTTP" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let norm = ruta.replace('\\', "/");
        // La ruta relativa puede empezar por el propio directorio (`handlers/a.rs`, sin `/`): se
        // compara con un separador delante para no casar `milrutas/`.
        let con_barras = format!("/{norm}");
        if !["/handlers/", "/rutas/", "/routes/"].iter().any(|d| con_barras.contains(d)) {
            return Vec::new();
        }
        let Some(patron) = SQL_DIRECTO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        vista.codigo.split('\n').enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if apoyo::es_definicion_de_patron(l) { return false; }
                !e.en_test(ln) && patron.is_match(l) && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "consulta en el handler; muévela al repositorio"))
            .collect()
    }
}
