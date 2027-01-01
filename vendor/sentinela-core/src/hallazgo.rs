/*! Un hallazgo y su serialización.

[por que] El mismo tipo alimenta la salida compacta para agentes y el `--json` para el tablero: si
hubiera dos formas, una se quedaría atrás. El orden es estable para que dos pasadas den el mismo
diff (y el sello de cierre pueda compararlas). */

use serde::Serialize;

/// V175 (H159 (3)): seguridad de un arreglo de receta única, declarada por la regla.
///
/// `Seguro` no cambia el comportamiento del programa (`check --fix` puede aplicarlo sin
/// revisar); `Inseguro` puede cambiarlo y exige una bandera extra (`--fix-inseguro`, H159 (2)).
/// Se serializa como `"seguro"` / `"inseguro"` en el campo `seguridad` de `--json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Seguridad {
    Seguro,
    Inseguro,
}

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
    /// V175: seguridad del arreglo cuando la regla trae `reemplazo`; sin receta no aparece.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seguridad: Option<Seguridad>,
}


impl Hallazgo {
    pub fn nuevo(regla: &'static str, ruta: &str, linea: usize, mensaje: impl Into<String>) -> Self {
        Self {
            regla, ruta: ruta.to_owned(), linea, mensaje: mensaje.into(),
            sugerencia: crate::sugerencias::de(regla),
            reemplazo: None,
            seguridad: None,
        }
    }

    /// Adjunta la línea corregida que arreglaría el hallazgo (campo `reemplazo` de `--json`) y
    /// su seguridad (campo `seguridad`), declarada por la regla.
    pub fn con_reemplazo(mut self, linea_corregida: impl Into<String>, seguridad: Seguridad) -> Self {
        self.reemplazo = Some(linea_corregida.into());
        self.seguridad = Some(seguridad);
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
        assert!(!json.contains("seguridad"), "sin reemplazo no hay seguridad: {json}");
        let con = sin.con_reemplazo("if valor is None:", Seguridad::Seguro);
        let json = serde_json::to_string(&con).unwrap_or_default();
        assert!(json.contains(r#""reemplazo":"if valor is None:""#), "con reemplazo: {json}");
    }

    /// V175 (H159 (3)): `seguridad` viaja junto a `reemplazo` y solo con él.
    #[test]
    fn v175_seguridad_junto_a_reemplazo() {
        let seguro = Hallazgo::nuevo("comparacion-none", "scripts/a.py", 2, "m")
            .con_reemplazo("if valor is None:", Seguridad::Seguro);
        let json = serde_json::to_string(&seguro).unwrap_or_default();
        assert!(json.contains(r#""seguridad":"seguro""#), "seguro: {json}");
        let inseguro = Hallazgo::nuevo("quita-llamada", "scripts/a.py", 2, "m")
            .con_reemplazo("pass", Seguridad::Inseguro);
        let json = serde_json::to_string(&inseguro).unwrap_or_default();
        assert!(json.contains(r#""seguridad":"inseguro""#), "inseguro: {json}");
        assert!(Hallazgo::nuevo("x", "scripts/a.py", 2, "m").seguridad.is_none(), "sin receta no hay seguridad");
    }
}
