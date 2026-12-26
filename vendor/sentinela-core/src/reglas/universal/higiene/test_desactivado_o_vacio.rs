/*! `test-desactivado-o-vacio`: una prueba apagada o que no prueba nada.

[por que es una regla] Un `it.skip` deja la suite en verde sin medir lo que decía medir; es peor que
no tener la prueba. El plan lo prohíbe salvo con motivo, así que aquí se ve en el diff.

[por que también el cuerpo vacío] `#[test] fn x() {}` compila, pasa y no comprueba nada: es un
apagado con otra forma. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::vista::Vista;

static APAGADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"(?i)\b(it|test|describe)\.skip\s*\(|\bxit\s*\(|\bxdescribe\s*\(|\bit\.todo\s*\(")
});
static IGNORAR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"#\[ignore\]")
});
static PRUEBA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"#\[(test|tokio::test)\]")
});
/// SG-127: marcadores de asercion o verificacion dentro del cuerpo de la prueba.
static ASERCION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"assert|matches!|\.expect\s*\(|should_panic|verificar_|comprobar_")
});
static FIRMA_VACIA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    crate::reglas::apoyo::compilar(r"fn\s+\w+\s*\([^)]*\)\s*\{\s*\}")
});

pub struct TestDesactivadoOVacio;

impl Regla for TestDesactivadoOVacio {
    fn nombre(&self) -> &'static str { "test-desactivado-o-vacio" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Prueba desactivada (`.skip`, `#[ignore]`) o con el cuerpo vacío" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            if APAGADA.as_ref().is_some_and(|r| r.is_match(linea)) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1, "prueba apagada; enciéndela o bórrala"));
                continue;
            }
            if IGNORAR.as_ref().is_some_and(|r| r.is_match(linea)) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                    "`#[ignore]` sin motivo: usa `#[ignore = \"<por qué>\"]`"));
                continue;
            }
            if PRUEBA.as_ref().is_some_and(|r| r.is_match(linea)) && cuerpo_vacio(&lineas, i) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1, "prueba sin cuerpo: no comprueba nada"));
                continue;
            }
            // SG-127: cuerpo no vacio pero sin ninguna asercion: ejecuta sin comprobar.
            if PRUEBA.as_ref().is_some_and(|r| r.is_match(linea)) && !tiene_asercion(&lineas, i) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                    "prueba sin aserción: ejecuta el código pero no comprueba nada (assert, matches!, expect o verificar_*)"));
            }
            if matches!(vista.lenguaje, crate::lenguaje::Lenguaje::Ts | crate::lenguaje::Lenguaje::Js) && es_it(linea) && !cuerpo_ts_vacio(&lineas, i) && !tiene_expect_ts(&lineas, i) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                    "prueba sin aserción: ejecuta el código pero no comprueba nada (expect)"));
            }
        }
        salida
    }
}

/// SG-127 (Rust): extrae el cuerpo de la fn de la prueba y busca una asercion.
/// `#[should_panic]` en las dos lineas previas tambien cuenta como verificacion.
fn tiene_asercion(lineas: &[&str], desde: usize) -> bool {
    let previas: String = lineas[desde.saturating_sub(2)..=desde.min(lineas.len().saturating_sub(1))].join(" ");
    if previas.contains("should_panic") { return true; }
    let Some(cuerpo) = cuerpo_de_prueba(lineas, desde) else { return true };
    if cuerpo.trim().is_empty() { return true; } // el vacio ya lo marca cuerpo_vacio
    ASERCION.as_ref().is_some_and(|r| r.is_match(&cuerpo))
}

/// Cuerpo (entre llaves) de la fn que sigue al atributo, o None si no se encuentra.
fn cuerpo_de_prueba(lineas: &[&str], desde: usize) -> Option<String> {
    let mut cuerpo = String::new();
    let mut profundidad: i32 = 0;
    let mut abierto = false;
    for linea in lineas.iter().skip(desde + 1).take(40) {
        for ch in linea.chars() {
            if abierto {
                match ch {
                    '{' => profundidad += 1,
                    '}' => { profundidad -= 1; if profundidad == 0 { return Some(cuerpo); } }
                    _ => cuerpo.push(ch),
                }
            } else if ch == '{' { abierto = true; profundidad = 1; }
        }
        if abierto { cuerpo.push('\n'); }
    }
    None
}

/// SG-127 (TS): cabecera de `it(`/`test(`.
fn es_it(linea: &str) -> bool {
    let t = linea.trim_start();
    (t.starts_with("it(") || t.starts_with("test(")) && !t.contains(".skip") && !t.contains(".todo")
}

/// SG-127 (TS): `expect(` en la ventana del cuerpo (hasta 15 lineas o el cierre).
fn tiene_expect_ts(lineas: &[&str], desde: usize) -> bool {
    lineas.iter().skip(desde).take(15).any(|l| l.contains("expect(") || l.contains("assert"))
}


/// SG-127 (TS): `() => {}` (en una o varias lineas) es cuerpo vacio, no «sin asercion».
fn cuerpo_ts_vacio(lineas: &[&str], desde: usize) -> bool {
    let ventana: String = lineas[desde..(desde + 15).min(lineas.len())].join(" ");
    let Some(resto) = ventana.split("=>").nth(1) else { return false };
    let resto = resto.trim_start();
    if !resto.starts_with('{') { return false; }
    resto[1..].trim_start().starts_with('}')
}

/// ¿La prueba que empieza en `desde` cierra su cuerpo en la misma línea o en las dos siguientes?
fn cuerpo_vacio(lineas: &[&str], desde: usize) -> bool {
    lineas.iter().enumerate()
        .filter(|(i, _)| *i > desde && *i <= desde + 3)
        .any(|(_, l)| FIRMA_VACIA.as_ref().is_some_and(|r| r.is_match(l)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hallazgos(lenguaje: crate::lenguaje::Lenguaje, texto: &str) -> usize {
        TestDesactivadoOVacio.analizar("a", &Vista::nueva(lenguaje, texto.to_owned())).len()
    }

    #[test]
    fn el_skip_y_el_ignore_disparan() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "it.skip(\"x\", () => {});\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "describe(\"x\", () => {\n  test(\"y\", () => {});\n});\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[ignore]\n#[test]\nfn t() { assert!(true); }\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[ignore = \"necesital taller\"]\n#[test]\nfn t() { assert!(true); }\n"), 0);
    }

    /// SG-127: prueba con cuerpo pero sin asercion dispara; con assert/helper/should_panic no.
    #[test]
    fn sg127_prueba_sin_asercion_dispara() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[test]\nfn t() { corre(); }\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[test]\nfn t() { corre(); assert!(ok()); }\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[test]\nfn t() { verificar_salida(); }\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[should_panic]\n#[test]\nfn t() { corre(); }\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[tokio::test]\nasync fn t() {\n    corre().await;\n}\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "it(\"x\", () => { corre(); });\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "it(\"x\", () => { expect(correr()).toBe(1); });\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "it(\"x\", () => {});\n"), 0, "cuerpo vacio TS: no es sin-asercion");
    }

    #[test]
    fn el_cuerpo_vacio_dispara() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[test]\nfn t() {}\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[test]\nfn t() { assert!(1 == 1); }\n"), 0);
    }
}
