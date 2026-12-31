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
    /// V152: línea corregida exacta cuando la regla puede calcular el arreglo sin ambigüedad.
    /// Se serializa como `reemplazo` en `--json`; si es `None` el campo no aparece.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reemplazo: Option<String>,
}

impl Hallazgo {
    pub fn nuevo(regla: &'static str, ruta: &str, linea: usize, mensaje: impl Into<String>) -> Self {
        Self {
            regla, ruta: ruta.to_owned(), linea, mensaje: mensaje.into(),
            sugerencia: crate::sugerencias::de(regla),
            reemplazo: None,
        }
    }

    /// Adjunta la línea corregida que arreglaría el hallazgo (campo `reemplazo` de `--json`).
    pub fn con_reemplazo(mut self, linea_corregida: impl Into<String>) -> Self {
        self.reemplazo = Some(linea_corregida.into());
        self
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn v152_reemplazo_solo_se_serializa_cuando_existe() {
        let sin = Hallazgo::nuevo("comparacion-none", "scripts/a.py", 1, "m");
        let json = serde_json::to_string(&sin).unwrap_or_default();
        assert!(!json.contains("reemplazo"), "sin reemplazo no hay campo: {json}");
        let con = sin.con_reemplazo("if valor is None:");
        let json = serde_json::to_string(&con).unwrap_or_default();
        assert!(json.contains(r#""reemplazo":"if valor is None:""#), "con reemplazo: {json}");
    }
}
