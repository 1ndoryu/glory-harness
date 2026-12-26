/*! `parametros-excesivos`: nueve parámetros son una estructura que no se escribió.

[por que 9] Hasta 8 sigue siendo legible en una llamada; a partir de 9 la llamada se parte y el
orden se confunde. En Rust `self` no cuenta: es el receptor, no un dato. */

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct ParametrosExcesivos;

impl Regla for ParametrosExcesivos {
    fn nombre(&self) -> &'static str { "parametros-excesivos" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Función con 9 o más parámetros" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        if e.es_test { return Vec::new(); }
        e.funciones.iter()
            .filter(|f| f.parametros >= 9 && !e.en_test(f.linea))
            .filter(|f| !apoyo::suprimida(ruta, vista, self.nombre(), f.linea))
            .map(|f| Hallazgo::nuevo(self.nombre(), ruta, f.linea,
                format!("`{}` recibe {} parámetros; agrúpalos", f.nombre, f.parametros)))
            .collect()
    }
}
