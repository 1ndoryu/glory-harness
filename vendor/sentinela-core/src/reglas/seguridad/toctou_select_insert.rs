/*! `toctou-select-insert`: comprobar con un `SELECT` y escribir con un `INSERT`/`UPDATE`.

[por que mide la distancia] Es el clásico «si no existe, insértalo» entre dos peticiones: dos
clientes ven «no existe» a la vez y uno de los dos inserta el duplicado. Cerca de 10 líneas es
donde cabe el patrón sin que sea otra función. `ON CONFLICT` / `INSERT OR IGNORE` no cuentan:
hacen que la base resuelva la carrera. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static LECTURA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\bselect\b[^;]*\bwhere\b")
});
static ESCRITURA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(insert\s+into|update\s+\w+\s+set)\b")
});
static SEGURO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(on\s+conflict|insert\s+or\s+(ignore|replace)|unique)")
});

pub struct ToctouSelectInsert;

impl Regla for ToctouSelectInsert {
    fn nombre(&self) -> &'static str { "toctou-select-insert" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`SELECT` de comprobación seguido de `INSERT`/`UPDATE` sin conflicto" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(lectura), Some(escritura), Some(seguro)) = (LECTURA.as_ref(), ESCRITURA.as_ref(), SEGURO.as_ref())
        else { return Vec::new() };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let lineas: Vec<&str> = vista.con_cadenas.split('\n').collect();
        let mut ultima_lectura: Option<usize> = None;
        for (i, linea) in lineas.iter().copied().enumerate() {
            let ln = i + 1;
            // Una función nueva no hereda la lectura de la anterior: mirar dos funciones vecinas
            // no es un «si no existe, insértalo».
            if e.funciones.iter().any(|f| f.linea == ln) {
                ultima_lectura = None;
            }
            // Una regla que busca SQL ve su propio patrón: eso no es una consulta.
            if lectura.is_match(linea) && !apoyo::en_literal_de_patron(linea, lectura.find(linea).map_or(0, |m| m.start())) {
                ultima_lectura = Some(ln);
            }
            let Some(lect) = ultima_lectura else { continue };
            if !escritura.is_match(linea) || ln.saturating_sub(lect) > 10
                || apoyo::en_literal_de_patron(linea, escritura.find(linea).map_or(0, |m| m.start()))
            {
                continue;
            }
            let ventana = lineas.get(i..(i + 6).min(lineas.len())).unwrap_or(&[]).join("\n");
            if seguro.is_match(&ventana) || e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                continue;
            }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                format!("comprobación en {lect} y escritura aquí: dos peticiones pueden crear el duplicado")));
            ultima_lectura = None;
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un SELECT en una función y un UPDATE en la siguiente no son una carrera del mismo alta.
    #[test]
    fn la_funcion_siguiente_no_hereda_la_lectura() {
        let texto = "pub async fn lee(pool: &PgPool) -> Result<i64, Error> {\n    sqlx::query_scalar(\"SELECT COUNT(*) FROM users WHERE activo = TRUE\")\n}\n\npub async fn marca(pool: &PgPool, id: i64) -> Result<(), Error> {\n    sqlx::query(\"UPDATE users SET visto = TRUE WHERE id = $1\")\n}\n";
        let v = Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned());
        assert!(ToctouSelectInsert.analizar("a.rs", &v).is_empty());
    }

    /// El mismo patrón dentro de una sola función sí es una comprobación seguida de escritura.
    #[test]
    fn la_misma_funcion_si_dispara() {
        let texto = "pub async fn alta(pool: &PgPool) -> Result<(), Error> {\n    sqlx::query_scalar(\"SELECT 1 FROM users WHERE email = $1\")\n        .bind(email).fetch_optional(pool).await?;\n    sqlx::query(\"INSERT INTO users (email) VALUES ($1)\")\n}\n";
        let v = Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned());
        assert_eq!(ToctouSelectInsert.analizar("a.rs", &v).len(), 1);
    }

    /// `ON CONFLICT` en la línea siguiente de un SQL multilínea ya resuelve la carrera.
    #[test]
    fn el_on_conflict_en_otra_linea_calla() {
        let texto = "pub async fn alta(pool: &PgPool) -> Result<(), Error> {\n    sqlx::query_scalar(\"SELECT 1 FROM users WHERE email = $1\").fetch_optional(pool).await?;\n    sqlx::query(\"INSERT INTO users (email) VALUES ($1)\n                 ON CONFLICT (email) DO UPDATE SET email = EXCLUDED.email\")\n        .execute(pool).await?;\n}\n";
        let v = Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned());
        assert!(ToctouSelectInsert.analizar("a.rs", &v).is_empty());
    }
}
