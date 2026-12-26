/*! `sql-interpolado`: una consulta que se arma pegando datos.

[por que dos formas] En TS se concatena o se interpola en la plantilla; en Rust se usa `format!`
con la consulta. Las consultas con `?`/`$1` no cuentan: son las parametrizadas.

[por que mira `con_cadenas`] La consulta vive dentro de la cadena; en `codigo` estaría en blanco. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// [por que la forma completa] `update` a secas es un método (`hash.update(...)`), no una sentencia;
/// `select` pelado es un `<select>` o una variable. Solo cuenta la sentencia con su forma.
static SQL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(select\s+.+\s+from|insert\s+into|update\s+\w+\s+set|delete\s+from)\b")
});
static FORMATO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(format!\s*\(|\.format\s*\(|\+\s*[a-zA-Z_$]|\$\{[^}]+\})")
});

/// ¿La línea mete un dato crudo en la consulta?
///
/// [por que una llamada no cuenta] `${sql(id)}` interpola el resultado de un ayudante que escapa;
/// `${id}` y `"… " + id` meten el valor tal cual. Sin esta distinción, todo código que usa un
/// escapador propio salía como inyección.
fn dato_crudo(linea: &str) -> bool {
    let mut resto = linea;
    while let Some(ini) = resto.find("${") {
        let tras = &resto[ini + 2..];
        let Some(fin) = tras.find('}') else { break };
        let dentro = tras[..fin].trim();
        let es_llamada = dentro.ends_with(')') && dentro.contains('(');
        if !es_llamada { return true; }
        resto = &tras[fin..];
    }
    // Concatenación con una variable: `… + id`. Un `+` con número o cadena literal no cuenta.
    let mut resto = linea;
    while let Some(pos) = resto.find('+') {
        let tras = resto[pos + 1..].trim_start();
        let primero = tras.chars().next().unwrap_or(' ');
        if primero.is_ascii_alphabetic() || primero == '_' || primero == '$' { return true; }
        resto = &resto[pos + 1..];
    }
    false
}

/// La coincidencia cae dentro de un literal de patrón: es la regla, no una consulta.
fn en_patron(linea: &str, patron: &Regex) -> bool {
    apoyo::en_literal_de_patron(linea, patron.find(linea).map_or(0, |m| m.start()))
}


/// SG-120: ¿hay un placeholder de `format!` que mete un dato ({var}, {}, {0}, {var:?})?
/// {{ y }} son escapes; un nombre en MAYUSCULAS es una constante de columnas, no un dato.
fn placeholder_peligroso(texto: &str) -> bool {
    let mut resto = texto;
    while let Some(ini) = resto.find('{') {
        let tras = &resto[ini + 1..];
        if let Some(mas) = tras.strip_prefix('{') { resto = mas; continue; }
        let Some(fin) = tras.find('}') else { break };
        let dentro = tras[..fin].trim();
        let nombre = dentro.split([':', '.']).next().unwrap_or("");
        let es_constante = nombre.chars().any(|c| c.is_ascii_uppercase())
            && nombre.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if !es_constante { return true; }
        resto = &tras[fin + 1..];
    }
    false
}

/// SG-120: ventana de lineas alrededor de la sentencia con un `format!` y placeholder peligroso.
/// Cubre el `format!` multilinea (la sentencia en una linea, los argumentos en las siguientes).
fn formato_rust_peligroso(lineas: &[&str], i: usize) -> bool {
    let desde = i.saturating_sub(2);
    let hasta = (i + 5).min(lineas.len());
    let ventana = lineas[desde..hasta].join("\n");
    ventana.contains("format!(") && placeholder_peligroso(&ventana)
}

pub struct SqlInterpolado;

impl Regla for SqlInterpolado {
    fn nombre(&self) -> &'static str { "sql-interpolado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Consulta SQL construida por concatenación o formato" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(sql), Some(formato)) = (SQL.as_ref(), FORMATO.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.con_cadenas.split('\n').collect();
        let mut salida = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let ln = i + 1;
            if apoyo::es_definicion_de_patron(l) || e.en_test(ln) || !sql.is_match(l) || en_patron(l, sql) { continue; }
            // SG-120: ademas de la concatenacion TS, el format! de Rust con {var}/{}/multilinea.
            let peligrosa = (formato.is_match(l) && dato_crudo(l)) || formato_rust_peligroso(&lineas, i);
            if peligrosa && !apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln, "consulta armada con datos; usa parámetros (`?` / `$1`)"));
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
        SqlInterpolado.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// El valor directo es inyección; el resultado de un escapador propio no.
    #[test]
    fn el_escapador_y_la_consulta_parametrizada_callan() {
        assert_eq!(cuenta("const q = `SELECT a FROM b WHERE id = '${id}'`;\n"), 1);
        assert_eq!(cuenta("const q = `SELECT a FROM b WHERE id = '${sql(id)}'`;\n"), 0);
        assert_eq!(cuenta("const q = `SELECT a FROM b WHERE id = ?`;\n"), 0);
        assert_eq!(cuenta("const q = 'SELECT a FROM b WHERE id = ' + id;\n"), 1);
        // Un método llamado `update` no es una sentencia.
        assert_eq!(cuenta("hash.update(`lock:${valor}`);\n"), 0);
        assert_eq!(cuenta("const q = `UPDATE b SET a = '${v}'`;\n"), 1);
    }

    fn cuenta_rs(texto: &str) -> usize {
        SqlInterpolado.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-120: format! con {var}, {} o multilinea dispara; la constante de columnas no.
    #[test]
    fn sg120_format_rust_con_placeholder_dispara_y_la_constante_no() {
        assert_eq!(cuenta_rs("let q = format!(\"SELECT a FROM b WHERE x = {filter}\");\n"), 1);
        assert_eq!(cuenta_rs("let q = format!(\"SELECT a FROM b WHERE x = {}\", id);\n"), 1);
        assert_eq!(cuenta_rs("let q = format!(\"SELECT a FROM b WHERE x = {0}\", id);\n"), 1);
        assert_eq!(cuenta_rs("let q = format!(\n    \"SELECT a FROM b WHERE x = {filter}\",\n);\n"), 1);
        assert_eq!(cuenta_rs("let q = format!(\"SELECT a FROM b WHERE x = {var:?}\");\n"), 1);
        assert_eq!(cuenta_rs("let q = format!(\"SELECT {COLUMNAS} FROM b\");\n"), 0);
        assert_eq!(cuenta_rs("let q = sqlx::query(\"SELECT a FROM b WHERE x = ?\");\n"), 0);
        assert_eq!(cuenta_rs("let q = format!(\"SELECT a FROM b WHERE x = {{literal}}\");\n"), 0);
    }
}
