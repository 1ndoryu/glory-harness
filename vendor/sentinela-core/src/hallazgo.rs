/*! Un hallazgo y su serialización.

[por que] El mismo tipo alimenta la salida compacta para agentes y el `--json` para el tablero: si
hubiera dos formas, una se quedaría atrás. El orden es estable para que dos pasadas den el mismo
diff (y el sello de cierre pueda compararlas). */

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hallazgo {
    pub regla: &'static str,
    pub ruta: String,
    pub linea: usize,
    pub mensaje: String,
    /// Arreglo recomendado, de una frase. Va en `--json` y en `sentinela explicar`.
    pub sugerencia: &'static str,
}

impl Hallazgo {
    pub fn nuevo(regla: &'static str, ruta: &str, linea: usize, mensaje: impl Into<String>) -> Self {
        Self {
            regla, ruta: ruta.to_owned(), linea, mensaje: mensaje.into(),
            sugerencia: crate::sugerencias::de(regla),
        }
    }

    pub fn clave(&self) -> String {
        format!("{}:{}:{}", self.ruta, self.linea, self.regla)
    }
}

/// Orden total: ruta, línea, regla. Dos pasadas sobre el mismo árbol deben coincidir byte a byte.
pub fn ordenar(hallazgos: &mut [Hallazgo]) {
    hallazgos.sort_by(|a, b| {
        (&a.ruta, a.linea, a.regla).cmp(&(&b.ruta, b.linea, b.regla))
    });
}
