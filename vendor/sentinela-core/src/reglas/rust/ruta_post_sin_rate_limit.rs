/*! `ruta-post-sin-rate-limit`: una ruta `POST` sin limitador en el mismo archivo ni en el router padre.

[por que] Es una ruta que escribe: sin límite, un cliente la repite y llena la base o el correo.
Solo cuenta si el archivo no menciona un limitador (`governor`, `rate_limit`, `GovernorLayer`);
la comprobación del router padre queda para el revisor, porque una regla que subiera por el
árbol de módulos haría el análisis dependiente del orden de lectura. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static POST: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"\.(route|nest)\s*\([^,]+,\s*[^)]*\bpost\s*\("#)
});
static LIMITADOR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(governor|rate_limit|ratelimit|GovernorLayer|tower_governor)")
});

pub struct RutaPostSinRateLimit;

impl Regla for RutaPostSinRateLimit {
    fn nombre(&self) -> &'static str { "ruta-post-sin-rate-limit" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "Ruta `POST` sin limitador de peticiones declarado" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(post), Some(limitador)) = (POST.as_ref(), LIMITADOR.as_ref()) else { return Vec::new() };
        if limitador.is_match(&vista.codigo) { return Vec::new(); }
        let e = vista.estructura(ruta);
        vista.con_cadenas.split('\n').enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if apoyo::es_definicion_de_patron(l) { return false; }
                !e.en_test(ln) && post.is_match(l) && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "ruta que escribe sin límite; añade `GovernorLayer` o limita en el padre"))
            .collect()
    }
}
