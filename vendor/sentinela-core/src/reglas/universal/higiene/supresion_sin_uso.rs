/*! `supresion-sin-uso`: una marca `sentinela-ok(<regla>)` que no calla ningún hallazgo.

[por que] Una supresión que nombra una regla inexistente (error de tecleo o regla renombrada), que
está mal escrita o que ya no tapa nada se lee como un aviso revisado y en realidad no hace nada: es
el `RUF100` de Ruff. Se quita esa única marca y se re-ejecuta la regla nombrada: si no aparece un
hallazgo en su línea ni en la siguiente, la marca sobra.

[por que una marca cada vez] Algunas reglas recuerdan la línea anterior (`shell-interpolado` no
cuenta dos veces el mismo constructo): quitar todas las marcas a la vez cambiaba lo que reporta la
regla y daba por muerta una marca que sí tapaba su hallazgo.

[por que excluye la documentación] `sentinela-ok(...)` aparece en las cabeceras `/*! … */` y en los
`///` de las propias reglas como ejemplo de sintaxis: no son supresiones.

[por que aparta las absolutas] `excepciones::es_absoluta` ignora toda marca; nombrar una absoluta
en un `sentinela-ok` no calla nada nunca. */

use std::collections::HashMap;

use crate::excepciones;
use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::{self, apoyo::{self, Zona}};
use crate::vista::Vista;

pub struct SupresionSinUso;

const MARCA: &str = "sentinela-ok(";

impl Regla for SupresionSinUso {
    fn nombre(&self) -> &'static str { "supresion-sin-uso" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`sentinela-ok` sin uso, mal formado o con regla desconocida" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let lineas: Vec<&str> = vista.original.split('\n').collect();
        let en_doc = lineas_en_doc(&lineas);
        let mut usos: HashMap<String, Vec<usize>> = HashMap::new();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let base = vista.inicio_lineas.get(i).copied().unwrap_or(0);
            salida.extend(hallazgos_de_linea(ruta, vista, linea, base, en_doc[i], i + 1, &mut usos));
        }
        salida
    }
}

/// Hallazgos de las marcas `sentinela-ok(` de una línea.
fn hallazgos_de_linea(ruta: &str, vista: &Vista, linea: &str, base: usize, en_doc: bool,
    numero: usize, usos: &mut HashMap<String, Vec<usize>>) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    for pos in posiciones_de_marca(linea) {
        if apoyo::zona(vista, base + pos) != Zona::Comentario { continue; }
        if en_doc || es_doc_en_linea(linea, vista, base, pos) { continue; }
        if let Some(mensaje) = revisar(ruta, vista, linea, pos, base, numero, usos) {
            salida.push(Hallazgo::nuevo("supresion-sin-uso", ruta, numero, mensaje));
        }
    }
    salida
}

/// Motivo por el que la marca de `linea` sobra, o `None` si es una supresión válida y usada.
fn revisar(ruta: &str, vista: &Vista, linea: &str, pos: usize, base: usize, numero: usize,
    usos: &mut HashMap<String, Vec<usize>>) -> Option<String> {
    let texto = linea.get(pos + MARCA.len()..)?;
    let Some(cierre) = texto.find(')') else {
        return Some(format!("`{MARCA}` sin cerrar: escribe `sentinela-ok(<regla>): <motivo>`"));
    };
    let nombre = &texto[..cierre];
    if !nombre_valido(nombre) {
        return Some(format!("`sentinela-ok({nombre})` mal formado: escribe `sentinela-ok(<regla>): <motivo>`"));
    }
    let Some(canonica) = canonica(nombre) else {
        if es_de_arbol(nombre) { return None; }
        return Some(format!("`sentinela-ok({nombre})`: esa regla no existe; revisa `sentinela reglas`"));
    };
    if excepciones::es_absoluta(canonica) {
        return Some(format!("`sentinela-ok({nombre})`: es una regla absoluta y no se calla con marcas"));
    }
    let largo = MARCA.len() + nombre.len() + 1;
    if calla(ruta, vista, canonica, numero, base + pos, largo, usos) { return None; }
    Some(format!("`sentinela-ok({nombre})` no calla ningún hallazgo; quita la marca"))
}

/// ¿La regla nombrada reporta en `numero` o en `numero + 1` al quitar esa única marca? Son las dos
/// líneas que `apoyo::suprimida` mira.
fn calla(ruta: &str, vista: &Vista, canonica: &str, numero: usize, pos: usize, largo: usize,
    usos: &mut HashMap<String, Vec<usize>>) -> bool {
    // Esta regla no honra marcas: una que la nombre nunca calla nada.
    if canonica == "supresion-sin-uso" { return false; }
    let Some(regla) = reglas::TODAS.iter().find(|r| r.nombre() == canonica) else { return true };
    if !regla.aplica(vista) { return false; }
    let lineas = usos.entry(format!("{canonica}@{pos}")).or_insert_with(|| {
        let limpia = vista_sin_marca(vista, pos, largo);
        regla.analizar(ruta, &limpia).iter().map(|h| h.linea).collect()
    });
    lineas.iter().any(|l| *l == numero || *l == numero + 1)
}

/// Nombre canónico en `TODAS` de una regla o de uno de sus alias.
fn canonica(nombre: &str) -> Option<&'static str> {
    if let Some(r) = reglas::TODAS.iter().find(|r| r.nombre() == nombre) { return Some(r.nombre()); }
    reglas::TODAS.iter().map(|r| r.nombre()).find(|n| apoyo::alias_de(n).contains(&nombre))
}

/// ¿Es una regla de árbol (o alias suyo)? Se calla por índice y no se re-ejecuta por archivo.
fn es_de_arbol(nombre: &str) -> bool {
    reglas::DE_ARBOL.iter().any(|n| *n == nombre || apoyo::alias_de(n).contains(&nombre))
}

fn nombre_valido(nombre: &str) -> bool {
    !nombre.is_empty() && nombre.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Desplazamientos de cada `sentinela-ok(` de la línea.
fn posiciones_de_marca(linea: &str) -> Vec<usize> {
    let mut salida = Vec::new();
    let mut desde = 0usize;
    while let Some(rel) = linea.get(desde..).and_then(|t| t.find(MARCA)) {
        salida.push(desde + rel);
        desde += rel + MARCA.len();
    }
    salida
}

/// Copia de la vista con esa única marca en blanco, conservando las longitudes.
fn vista_sin_marca(vista: &Vista, pos: usize, largo: usize) -> Vista {
    let mut texto = vista.original.clone();
    if texto.is_char_boundary(pos) && pos + largo <= texto.len() {
        texto.replace_range(pos..pos + largo, &" ".repeat(largo));
    }
    let mut limpia = Vista::nueva(vista.lenguaje, texto);
    if vista.es_test_forzado() { limpia.marcar_test(); }
    limpia
}

/// Marca las líneas que empiezan dentro de un bloque `/*! … */` o `/** … */`.
fn lineas_en_doc(lineas: &[&str]) -> Vec<bool> {
    let mut salida = Vec::with_capacity(lineas.len());
    let mut doc = false;
    for linea in lineas {
        salida.push(doc);
        if doc {
            if linea.contains("*/") { doc = false; }
            continue;
        }
        let Some(p) = linea.find("/*") else { continue };
        let resto = &linea[p..];
        let abre_doc = (resto.starts_with("/*!") || resto.starts_with("/**")) && !resto.starts_with("/**/");
        if abre_doc && !resto[3..].contains("*/") { doc = true; }
    }
    salida
}

/// ¿El comentario de esta línea es de documentación (`///`, `//!`, `/*!`, `/**`)?
///
/// [por que mira `con_cadenas` hacia atrás] El inicio del comentario es el primer byte en blanco
/// seguido de la marca: un `//` dentro de una cadena anterior no confunde la detección.
fn es_doc_en_linea(linea: &str, vista: &Vista, base: usize, pos: usize) -> bool {
    let con = vista.con_cadenas.as_bytes();
    let mut ini = base + pos;
    while ini > base && matches!(con.get(ini - 1), Some(b' ') | Some(b'\t')) { ini -= 1; }
    let Some(comentario) = linea.get(ini - base..pos) else { return false };
    let comentario = comentario.trim_start();
    comentario.starts_with("///") || comentario.starts_with("//!")
        || comentario.starts_with("/*!") || comentario.starts_with("/**")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    fn cuenta(lenguaje: Lenguaje, texto: &str) -> usize {
        SupresionSinUso.analizar("a", &Vista::nueva(lenguaje, texto.to_owned())).len()
    }

    #[test]
    fn una_marca_que_no_calla_nada_dispara() {
        assert_eq!(cuenta(Lenguaje::Rust,
            "// sentinela-ok(funcion-larga): motivo suficientemente largo\nfn a() {}\n"), 1);
    }

    #[test]
    fn una_marca_que_calla_un_hallazgo_no_dispara() {
        let arriba = "// sentinela-ok(panico-en-produccion-rs): motivo suficientemente largo\nfn a() { x.unwrap(); }\n";
        assert_eq!(cuenta(Lenguaje::Rust, arriba), 0);
        let misma = "fn a() { x.unwrap(); } // sentinela-ok(panico-en-produccion-rs): motivo suficientemente largo\n";
        assert_eq!(cuenta(Lenguaje::Rust, misma), 0);
    }

    /// Caso real de `ram.rs`: la primera marca tapa el ancla de `format!`; la segunda tapa
    /// `Command::new("pwsh")`, que solo es ancla nueva porque la línea anterior quedó callada.
    /// Quitar todas las marcas a la vez daba por muerta la segunda.
    #[test]
    fn una_marca_que_tapa_el_ancla_sigue_siendo_usada() {
        let texto = concat!(
            "// sentinela-ok(shell-interpolado): la lista va citada y la ruta se valida antes\n",
            "let orden = format!(\"Start-Process pwsh -ArgumentList {lista}\");\n",
            "// sentinela-ok(shell-interpolado): la orden ya va citada; -Command es el verbo\n",
            "let estado = Command::new(\"pwsh\").args([\"-Command\", &orden]).status();\n",
        );
        assert_eq!(cuenta(Lenguaje::Rust, texto), 0);
    }

    #[test]
    fn una_regla_desconocida_dispara() {
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(regla-inventada): motivo suficientemente largo\nconst a = 1;\n"), 1);
    }

    #[test]
    fn una_marca_mal_formada_dispara() {
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(any-explicito motivo suficientemente largo\nconst a = 1;\n"), 1);
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(): motivo suficientemente largo\nconst a = 1;\n"), 1);
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok( any-explicito ): motivo suficientemente largo\nconst a = 1;\n"), 1);
    }

    #[test]
    fn una_absoluta_no_se_calla_con_marcas() {
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(secreto-hardcodeado): motivo suficientemente largo\nconst a = 1;\n"), 1);
    }

    #[test]
    fn el_alias_se_resuelve_a_su_regla_canonica() {
        assert_eq!(cuenta(Lenguaje::Rust,
            "// sentinela-ok(sqlx-query-sin-macro): motivo suficientemente largo\nconst a = 1;\n"), 1);
        // Un alias de una regla de árbol no se re-ejecuta por archivo: se acepta.
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(class-orphan): motivo suficientemente largo\nconst a = 1;\n"), 0);
    }

    #[test]
    fn la_documentacion_y_las_cadenas_no_son_marcas() {
        assert_eq!(cuenta(Lenguaje::Rust, "/// sentinela-ok(regla-inventada): ejemplo\nfn a() {}\n"), 0);
        assert_eq!(cuenta(Lenguaje::Rust,
            "/*! Cabecera.\n\nUsa `sentinela-ok(regla-inventada): motivo` para callar.\n*/\nfn a() {}\n"), 0);
        assert_eq!(cuenta(Lenguaje::Rust, "let e = format!(\"sentinela-ok({regla})\");\n"), 0);
    }

    #[test]
    fn la_propia_regla_no_es_callable() {
        assert_eq!(cuenta(Lenguaje::Ts,
            "// sentinela-ok(supresion-sin-uso): motivo suficientemente largo\nconst a = 1;\n"), 1);
    }
}
