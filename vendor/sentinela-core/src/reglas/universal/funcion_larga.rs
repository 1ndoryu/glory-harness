/*! `funcion-larga`: una función que no cabe en una pantalla.

[por que 70/100] En TS el límite práctico es 70 líneas (una función más larga suele llevar dos
responsabilidades); en Rust 100, porque el manejo de errores y los tipos empujan el cuerpo. Se
cuenta la firma y no se cuentan los comentarios (`vista.codigo` ya los tiene en blanco). */

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct FuncionLarga;

impl Regla for FuncionLarga {
    fn nombre(&self) -> &'static str { "funcion-larga" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Función más larga que el límite del lenguaje (70 TS/Py / 100 Rust)" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        if e.es_test { return Vec::new(); }
        let tope = if vista.lenguaje == Lenguaje::Rust { 100 } else { 70 };
        e.funciones.iter()
            .filter(|f| f.lineas > tope && !e.en_test(f.linea))
            .filter(|f| !apoyo::suprimida(ruta, vista, self.nombre(), f.linea))
            .map(|f| Hallazgo::nuevo(self.nombre(), ruta, f.linea,
                format!("`{}` ocupa {} líneas (tope {tope}); extrae una pieza", f.nombre, f.lineas)))
            .collect()
    }
}
