/*! `n-plus-1-query`: una consulta dentro de un bucle.

[por que se mira la ventana] La consulta y el bucle rara vez están en la misma línea. Se abre un
bucle (`for`, `.map`, `.forEach`, `while`) y se cierra con su llave; si dentro aparece una llamada
de consulta, el patrón es N+1 aunque esté partido en varias líneas.

[por que no cuenta `join!`] Una consulta por iteración con `join_all` sigue siendo N consultas;
lo que se evita es el viaje redondo por elemento. La regla solo avisa; el arreglo es del autor. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static BUCLE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(for\s*\(|for\s+[a-zA-Z_].*\bin\b|while\s*\(|\.(map|forEach|filter)\s*\()")
});
/// [por que la forma completa de SQL] `SELECT` pelado aparece en un `<select`, en un nombre de
/// variable y dentro de una expresión regular (`/<select[\\s>]/`): los tres se marcaban como
/// consulta. Una sentencia real lleva su verbo y su complemento en la misma línea.
static CONSULTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(sqlx::query|\.query\(|\.fetch_one\(|\.fetch_all\(|\bSELECT\b[^\n]*\bFROM\b|\bINSERT\s+INTO\b|\bUPDATE\b[^\n]*\bSET\b|\bDELETE\s+FROM\b)")
});
/// `.execute(…)` a secas es de cualquier cliente: un `ssh.execute(&format!("docker ps"))` también
/// lo lleva. Solo cuenta como consulta si la misma línea nombra la base (`pool`, `db`, `stmt`…).
static EJECUTA: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\.execute\("));
static BASE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(pool|conn|db|tx|stmt|sqlite|postgres|mysql|sqlx|rusqlite)\b")
});

pub struct NPlus1Query;

/// Si la línea es una consulta dentro del bucle (y nadie la ha silenciado), su hallazgo.
fn consulta_en_bucle(consulta: &Regex, ruta: &str, vista: &Vista, (linea, ln, ini): (&str, usize, usize)) -> Option<Hallazgo> {
    let e = vista.estructura(ruta);
    let m = consulta.find(linea).or_else(|| {
        let ejecuta = EJECUTA.as_ref()?.find(linea)?;
        BASE.as_ref()?.is_match(linea).then_some(ejecuta)
    })?;
    // El patrón de una regla de Rust no es una consulta, aunque su texto empiece por `SELECT`.
    if apoyo::en_literal_de_patron(linea, m.start()) { return None; }
    // Un analizador que busca SQL con una regex (`/SELECT\s+\*\s+FROM/.test(…)`) no viaja a la base.
    if [".test(", ".match(", "RegExp", ".exec("].iter().any(|r| linea.contains(r)) { return None; }
    if e.en_test(ln) || apoyo::suprimida(ruta, vista, "n-plus-1-query", ln) {
        return None;
    }
    Some(Hallazgo::nuevo("n-plus-1-query", ruta, ln,
        format!("consulta dentro del bucle de la línea {ini}: N+1 viajes a la base")))
}

impl Regla for NPlus1Query {
    fn nombre(&self) -> &'static str { "n-plus-1-query" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Consulta a base de datos dentro de un bucle" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(bucle), Some(consulta)) = (BUCLE.as_ref(), CONSULTA.as_ref()) else { return Vec::new() };
        let mut salida = Vec::new();
        let mut abierto: Option<(usize, i32)> = None;
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            let ln = i + 1;
            if let Some((ini, nivel)) = abierto.as_mut() {
                salida.extend(consulta_en_bucle(consulta, ruta, vista, (linea, ln, *ini)));
                *nivel += linea.matches('{').count() as i32 - linea.matches('}').count() as i32;
                if *nivel <= 0 { abierto = None; }
                continue;
            }
            if bucle.is_match(linea) && linea.contains('{') {
                let nivel = linea.matches('{').count() as i32 - linea.matches('}').count() as i32;
                if nivel > 0 { abierto = Some((ln, nivel)); }
            }
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        NPlus1Query.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// La consulta real en el bucle dispara; un `<select` en una expresión regular, no.
    #[test]
    fn la_consulta_real_dispara_y_el_select_en_regex_calla() {
        let real = "for (const id of ids) {\n  const fila = await db.query('SELECT a FROM b WHERE id = $1', [id]);\n}\n";
        assert_eq!(cuenta(real), 1);
        let falso = "for (const linea of lineas) {\n  if (/<select[\\s>]/.test(linea)) {\n    lista.push(linea);\n  }\n}\n";
        assert_eq!(cuenta(falso), 0, "un `<select` no es una consulta");
    }

    /// `.execute(` solo es una consulta si la línea nombra la base: un `ssh.execute` no lo es.
    #[test]
    fn el_execute_de_un_cliente_remoto_no_es_consulta() {
        let ssh = "for intento in 1..=3 {\n    let ps = ssh\n        .execute(&format!(\"docker ps\"))\n        .await?;\n}\n";
        assert_eq!(cuenta(ssh), 0, "un shell remoto no consulta la base");
        let sql = "for id in ids {\n    stmt.execute(params![id]);\n}\n";
        assert_eq!(cuenta(sql), 1, "un `stmt` es la base");
    }

    /// Un analizador que busca SQL con una regex no consulta la base.
    #[test]
    fn la_regex_que_busca_sql_en_un_bucle_no_es_una_consulta() {
        let texto = "for (let i = 0; i < lineas.length; i++) {\n  if (/SELECT\\s+\\*\\s+FROM/i.test(lineas[i])) {\n    const m = lineas[i].match(/FROM\\s+(\\w+)/i);\n  }\n}\n";
        assert_eq!(cuenta(texto), 0);
    }
}
