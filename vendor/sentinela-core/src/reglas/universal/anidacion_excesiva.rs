/*! `anidacion-excesiva`: cinco niveles de llaves son una función dentro de cuatro `if`.

[por que se mide por archivo] `estructura` ya lame la profundidad en el mismo pase; una regla que
recorriera bloques por su cuenta daría otra cifra para el mismo archivo. */

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct AnidacionExcesiva;

impl Regla for AnidacionExcesiva {
    fn nombre(&self) -> &'static str { "anidacion-excesiva" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Bloques anidados más de 4 niveles" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        if e.profundidad_maxima <= 4 || e.es_test { return Vec::new(); }
        if apoyo::suprimida(ruta, vista, self.nombre(), e.linea_profundidad) { return Vec::new(); }
        let unidad = if vista.lenguaje == Lenguaje::Py { "indentación" } else { "llaves" };
        vec![Hallazgo::nuevo(self.nombre(), ruta, e.linea_profundidad,
            format!("{} niveles de {unidad}; devuelve pronto o extrae", e.profundidad_maxima))]
    }
}
