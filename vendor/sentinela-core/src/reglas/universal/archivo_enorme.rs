/*! `archivo-enorme`: un archivo que ya nadie lee entero.

[por que 450] Medido sobre `workspace-manager`: los archivos que costaban una sesión de agente
para entenderlos rondaban las 500 líneas efectivas. 450 avisa antes; los tests no cuentan y la
deuda heredada no se resuelve reescribiendo, se parte. */

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct ArchivoEnorme;

impl Regla for ArchivoEnorme {
    fn nombre(&self) -> &'static str { "archivo-enorme" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Archivo con más de 450 líneas efectivas" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        if e.es_test || e.lineas_efectivas <= 450 { return Vec::new(); }
        if apoyo::suprimida(ruta, vista, self.nombre(), 1) { return Vec::new(); }
        vec![Hallazgo::nuevo(self.nombre(), ruta, 1,
            format!("{} líneas efectivas; parte el archivo", e.lineas_efectivas))]
    }
}
