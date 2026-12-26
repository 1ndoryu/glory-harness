/*! `directorio-abarrotado`: una carpeta con más de 12 archivos fuente ya es un módulo sin nombre.

[por que 12] En el área los directorios pequeños de un producto llegan a 10 contando pruebas y
utilidades; 12 deja margen. La cifra se calcula sobre el árbol entero, así que la regla no ve un
archivo sino la lista completa: el motor la llama una vez con todas las rutas fuente.
*/

use std::collections::BTreeMap;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::vista::Vista;

/// Agregado por carpeta; se calcula una vez y no por archivo.
pub fn hallazgos(rutas: &[String]) -> Vec<Hallazgo> {
    let mut por_dir: BTreeMap<&str, usize> = BTreeMap::new();
    for ruta in rutas {
        let dir = ruta.rsplit_once('/').map(|(d, _)| d).unwrap_or(".");
        *por_dir.entry(dir).or_default() += 1;
    }
    por_dir
        .into_iter()
        .filter(|(_, n)| *n > 12)
        .map(|(dir, n)| {
            Hallazgo::nuevo(
                "directorio-abarrotado",
                dir,
                1,
                format!("{n} archivos fuente; divide por responsabilidad"),
            )
        })
        .collect()
}

pub struct DirectorioAbarrotado;

impl Regla for DirectorioAbarrotado {
    fn nombre(&self) -> &'static str { "directorio-abarrotado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Carpeta con más de 12 archivos fuente" }

    /// Se agrega en el motor con `hallazgos`; por archivo no tiene nada que decir.
    fn analizar(&self, _ruta: &str, _vista: &Vista) -> Vec<Hallazgo> { Vec::new() }
}
