/*! Contrato de una regla y la tabla central.

[por que el registro es estático] Una tabla `&'static [&'static dyn Regla]` evita inventar
mecanismos de descubrimiento: añadir una regla es un archivo nuevo y una línea aquí, y el
compilador avisa si falta cualquiera de las dos. */

use crate::hallazgo::Hallazgo;
use crate::vista::Vista;

/// Extensiones que la regla puede ver. Una regla Rust no corre sobre CSS aunque el archivo exista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Familia {
    Universal,
    Rust,
    Ts,
    Css,
}

pub trait Regla: Sync {
    fn nombre(&self) -> &'static str;
    fn familia(&self) -> Familia;
    fn descripcion(&self) -> &'static str;
    /// Analiza un archivo ya pre-procesado. Debe ser pura: mismo `Vista`, mismos hallazgos.
    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo>;

    /// Solo si el lenguaje coincide con la familia. Universal aplica a todos los lenguajes fuente.
    fn aplica(&self, vista: &Vista) -> bool {
        use crate::lenguaje::Lenguaje as L;
        match self.familia() {
            Familia::Universal => vista.lenguaje.es_fuente(),
            Familia::Rust => vista.lenguaje == L::Rust,
            Familia::Ts => matches!(vista.lenguaje, L::Ts | L::Js),
            Familia::Css => vista.lenguaje == L::Css,
        }
    }
}

/// Tabla central. `TODAS` se construye en `reglas/mod.rs`.
pub type Tabla = &'static [&'static dyn Regla];
