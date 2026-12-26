/*! Estructura de un archivo en un solo pase: funciones, profundidad de bloques y pruebas.

[por que aquí] Cuatro reglas necesitan lo mismo (dónde empieza y acaba una función, cuántas
llaves hay abiertas, qué líneas son de prueba). Calcularlo una vez por archivo evita que cada
regla recorra el texto otra vez y que cada una derive rangos distintos.

La profundidad se calcula sobre `vista.codigo` (sin cadenas ni comentarios): un `{` dentro de una
cadena no abre un bloque. */

use crate::lenguaje::Lenguaje;
use crate::vista::Vista;

#[derive(Debug, Clone)]
pub struct Funcion {
    /// Línea de la firma (1-based).
    pub linea: usize,
    /// Líneas del cuerpo, contando la firma y sin comentarios.
    pub lineas: u32,
    /// Parámetros a nivel 0 de la firma; en Rust `self` no cuenta.
    pub parametros: u32,
    pub nombre: String,
}

/// Tramo de líneas de prueba, 1-based e inclusivo.
#[derive(Debug, Clone, Copy)]
pub struct Rango {
    pub desde_linea: usize,
    pub hasta_linea: usize,
}

#[derive(Debug)]
pub struct Estructura {
    pub funciones: Vec<Funcion>,
    /// Profundidad máxima de llaves alcanzada en el archivo.
    pub profundidad_maxima: u32,
    /// Línea donde se alcanzó esa profundidad (para el mensaje del hallazgo).
    pub linea_profundidad: usize,
    /// Líneas no vacías ni de comentario.
    pub lineas_efectivas: u32,
    pub es_test: bool,
    /// Tramos `#[cfg(test)] mod … { … }`, 1-based e inclusivos.
    pub rangos_test: Vec<Rango>,
}

impl Estructura {
    pub fn en_test(&self, linea: usize) -> bool {
        self.es_test || self.rangos_test.iter().any(|r| linea >= r.desde_linea && linea <= r.hasta_linea)
    }
}

pub fn analizar(ruta: &str, vista: &Vista) -> Estructura {
    let lineas: Vec<&str> = vista.codigo.split('\n').collect();
    let mut e = Estructura {
        funciones: Vec::new(),
        profundidad_maxima: 0,
        linea_profundidad: 1,
        lineas_efectivas: 0,
        es_test: ruta_es_test(ruta) || vista.es_test_forzado(),
        rangos_test: Vec::new(),
    };
    let mut profundidad = 0u32;
    let mut abierta: Option<Abierta> = None; // función cuya firma ya se vio
    let mut tramo_test: Option<usize> = None;
    let mut pendiente_test = false;

    for (i, texto) in lineas.iter().enumerate() {
        let linea = i + 1;
        let t = texto.trim();

        if t.starts_with("#[cfg(test)]") { pendiente_test = true; }

        if !t.is_empty() { e.lineas_efectivas += 1; }
        let abre = t.bytes().filter(|b| *b == b'{').count() as u32;
        let cierra = t.bytes().filter(|b| *b == b'}').count() as u32;

        // Firma: se guarda y su cuerpo empieza en la línea donde por fin se abre la llave.
        if abierta.is_none() {
            if let Some((nombre, params)) = firma(t, vista.lenguaje) {
                abierta = Some(Abierta { nombre, params, linea, nivel: profundidad, efectivas: 0, abierta: false });
            }
        }

        profundidad = profundidad.saturating_add(abre).saturating_sub(cierra);
        if profundidad > e.profundidad_maxima {
            e.profundidad_maxima = profundidad;
            e.linea_profundidad = linea;
        }

        let mut cerrar = false;
        if pendiente_test && abre > 0 {
            tramo_test = Some(linea);
            pendiente_test = false;
        }
        if let Some(f) = abierta.as_mut() {
            if abre > 0 { f.abierta = true; }
            if f.abierta && !t.is_empty() { f.efectivas += 1; }
            cerrar = f.abierta && profundidad <= f.nivel;
        }
        // Se saca de `abierta` para moverla a la lista; prestarla no compila.
        if cerrar {
            if let Some(cerrada) = abierta.take() { cerrada.cerrar(&mut e.funciones); }
        }

        if let Some(ini) = tramo_test {
            if profundidad == 0 && !t.starts_with("#[cfg(test)]") && !t.is_empty() {
                e.rangos_test.push(Rango { desde_linea: ini, hasta_linea: linea });
                tramo_test = None;
                pendiente_test = false;
            }
        }
    }
    if let Some(f) = abierta.take() { f.cerrar(&mut e.funciones); }
    if let Some(ini) = tramo_test { e.rangos_test.push(Rango { desde_linea: ini, hasta_linea: lineas.len() }); }
    e
}

struct Abierta {
    nombre: String,
    params: u32,
    linea: usize,
    nivel: u32,
    efectivas: u32,
    abierta: bool,
}

impl Abierta {
    fn cerrar(self, destino: &mut Vec<Funcion>) {
        destino.push(Funcion { linea: self.linea, lineas: self.efectivas, parametros: self.params, nombre: self.nombre });
    }
}

/// `*.test.*`, `*.spec.*` y cualquier ruta bajo un directorio `tests/`.
pub fn ruta_es_test(ruta: &str) -> bool {
    let norm = ruta.replace('\\', "/").to_ascii_lowercase();
    let archivo = norm.rsplit('/').next().unwrap_or("");
    // [por que los nombres en español] En este taller un módulo de pruebas se llama `pruebas.rs`
    // (Rust) y si no se reconoce, sus `sqlx::query` de limpieza salen como deuda de producción.
    let modulo_de_pruebas = archivo == "pruebas.rs" || archivo == "tests.rs"
        || archivo.starts_with("test_") || archivo.starts_with("pruebas_")
        || archivo.starts_with("tests_") || archivo == "e2e.rs" || archivo.starts_with("e2e_")
        || archivo.ends_with("_test.rs") || archivo.ends_with("_pruebas.rs") || archivo.ends_with("_e2e.rs");
    modulo_de_pruebas
        || archivo.contains(".test.") || archivo.contains(".spec.") || archivo.contains(".e2e.")
        || norm.contains("/tests/") || norm.starts_with("tests/")
        || norm.contains("/test/") || norm.starts_with("test/")
        || norm.contains("/e2e/") || norm.contains("/pruebas/") || norm.ends_with("/pruebas")
}

/// Nombre y aridad de una línea que abre una función (Rust `fn`; TS/JS `function` y flechas `= (`).
fn firma(texto: &str, lenguaje: Lenguaje) -> Option<(String, u32)> {
    match lenguaje {
        Lenguaje::Rust => {
            let pos = buscar_palabra(texto, "fn ")?;
            let resto = texto.get(pos + 3..)?;
            let nombre: String = resto.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let abre = resto.find('(')?;
            Some((nombre, contar_parametros(resto.get(abre + 1..)?, true)))
        }
        Lenguaje::Ts | Lenguaje::Js => {
            let pos = buscar_palabra(texto, "function ")?;
            let resto = texto.get(pos + 9..)?;
            let nombre: String = resto.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect();
            let abre = resto.find('(')?;
            Some((nombre, contar_parametros(resto.get(abre + 1..)?, false)))
        }
        _ => None,
    }
}

/// Posición de `palabra` con frontera a la izquierda.
///
/// [por que no se mira la derecha] La palabra incluye su espacio final (`"fn "`), y a su derecha
/// viene el nombre de la función: `fn suma(` es un acierto, no un identificador mayor.
fn buscar_palabra(texto: &str, palabra: &str) -> Option<usize> {
    let mut desde = 0;
    while let Some(p) = texto.get(desde..)?.find(palabra) {
        let pos = desde + p;
        let antes = texto.as_bytes().get(pos.wrapping_sub(1)).copied();
        let previo_ok = pos == 0 || !antes.is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_');
        if previo_ok { return Some(pos); }
        desde = pos + palabra.len();
    }
    None
}

/// Comas a nivel 0 en el tramo de la firma; en Rust `self` / `&mut self` no cuentan.
pub fn contar_parametros(tramo: &str, rust: bool) -> u32 {
    let mut nivel = 0i32;
    let mut trozos = String::new();
    for c in tramo.chars() {
        match c {
            '(' | '[' | '<' => nivel += 1,
            ')' | ']' | '>' => nivel -= 1,
            ',' if nivel <= 0 => trozos.push('\u{1}'),
            c if nivel <= 0 => trozos.push(c),
            _ => {}
        }
        if nivel < 0 { break; }
    }
    trozos.split('\u{1}').filter(|t| {
        let t = t.trim();
        !t.is_empty() && !(rust && t.trim_start_matches('&').trim_start_matches("mut ").trim() == "self")
    }).count() as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_parametros_rust_sin_self() {
        assert_eq!(contar_parametros("&self, a: u8, b: Vec<u8>, c: HashMap<K, V>)", true), 3);
        assert_eq!(contar_parametros(")", true), 0);
    }

    #[test]
    fn detecta_funciones_y_su_tamano() {
        let v = Vista::nueva(Lenguaje::Rust, "fn a() {\n    x();\n}\n\nfn b() {}\n".into());
        let e = analizar("x.rs", &v);
        assert_eq!(e.funciones.len(), 2);
        assert_eq!(e.funciones[0].nombre, "a");
        assert_eq!(e.funciones[0].lineas, 3);
    }

    /// Un módulo de pruebas con nombre español no lleva `#[cfg(test)]`: el archivo lo delata.
    #[test]
    fn el_modulo_de_pruebas_en_espanol_se_reconoce() {
        assert!(ruta_es_test("src/services/marketplace/pruebas.rs"));
        assert!(ruta_es_test("crates/x/tests/loquesea.rs"));
        assert!(ruta_es_test("src/test/suite/index.ts"));
        assert!(ruta_es_test("crates/x/tests_lectura.rs"), "SG-118: tests_*.rs");
        assert!(ruta_es_test("e2e.rs"), "SG-118: e2e.rs");
        assert!(ruta_es_test("src/e2e_tests.rs"), "SG-118: e2e_*");
        assert!(!ruta_es_test("src/seguridad.rs"), "SG-118: seguridad.rs es produccion");
        assert!(!ruta_es_test("src/handlers/pagos.rs"));
        assert!(!ruta_es_test("src/testing/pagos.ts"), "`testing/` no es `test/`");
    }

    #[test]
    fn reconoce_bloques_de_prueba() {
        let texto = "fn a() {}\n#[cfg(test)]\nmod t {\n    #[test]\n    fn x() {}\n}\n";
        let v = Vista::nueva(Lenguaje::Rust, texto.into());
        let e = analizar("x.rs", &v);
        assert!(e.en_test(5), "la prueba debe quedar dentro del rango de test");
        assert!(!e.en_test(1));
    }
}
