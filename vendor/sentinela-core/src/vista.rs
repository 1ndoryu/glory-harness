/*! Vista léxica de un archivo: el texto original y dos copias enmascaradas del mismo tamaño.

[por que dos copias] Las reglas que buscan código (llaves, firmas, anidación) necesitan que un
`{` dentro de una cadena no cuente; las que buscan datos (SQL, comandos, secretos) necesitan ver
el contenido de las cadenas. Ambas copias conservan los desplazamientos de bytes, así que un
acierto se traduce a `archivo:línea` sin recalcular nada.

Un solo pase por archivo: `O(n)` en lugar de una regex por regla sobre el texto entero. */

use std::sync::OnceLock;

use crate::estructura::Estructura;
use crate::lenguaje::Lenguaje;

#[derive(Debug)]
pub struct Vista {
    pub lenguaje: Lenguaje,
    /// Texto tal cual: lo que se lee al mostrar un hallazgo.
    pub original: String,
    /// Comentarios en blanco, cadenas intactas.
    pub con_cadenas: String,
    /// Comentarios y contenido de cadenas en blanco (las comillas se conservan).
    pub codigo: String,
    /// Desplazamiento donde empieza cada línea (la primera es 0).
    pub inicio_lineas: Vec<usize>,
    /// Estructura calculada una vez: varias reglas la necesitan y sería un recorrido por regla.
    estructura: OnceLock<Estructura>,
    /// SG-118: el motor marca el archivo si su padre lo declara `#[cfg(test)] mod X;`.
    test_forzado: bool,
}

impl Vista {
    pub fn nueva(lenguaje: Lenguaje, original: String) -> Self {
        let (con_cadenas, codigo) = enmascarar(lenguaje, &original);
        let inicio_lineas = inicio_lineas(&original);
        Self { lenguaje, original, con_cadenas, codigo, inicio_lineas, estructura: OnceLock::new(), test_forzado: false }
    }

    /// SG-118: marca este archivo como prueba (declarado por su padre); llamar antes de `estructura()`.
    pub fn marcar_test(&mut self) { self.test_forzado = true; }

    pub fn es_test_forzado(&self) -> bool { self.test_forzado }

    /// Funciones, profundidad y tramos de prueba del archivo, calculados la primera vez.
    pub fn estructura(&self, ruta: &str) -> &Estructura {
        self.estructura.get_or_init(|| crate::estructura::analizar(ruta, self))
    }

    /// Línea (1-based) de un desplazamiento de bytes.
    pub fn linea_de(&self, offset: usize) -> usize {
        match self.inicio_lineas.binary_search(&offset) {
            Ok(i) => i + 1,
            Err(i) => i,
        }
    }

    pub fn texto_linea(&self, linea: usize) -> &str {
        let ini = self.inicio_lineas.get(linea.saturating_sub(1)).copied().unwrap_or(self.original.len());
        let fin = self.inicio_lineas.get(linea).copied().unwrap_or(self.original.len());
        self.original.get(ini..fin).unwrap_or("")
    }
}

fn inicio_lineas(texto: &str) -> Vec<usize> {
    let mut v = vec![0];
    v.extend(texto.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
    v
}

/// Enmascara comentarios (y, en la segunda copia, también el interior de las cadenas).
fn enmascarar(lenguaje: Lenguaje, texto: &str) -> (String, String) {
    let mut con = texto.as_bytes().to_vec();
    let mut cod = texto.as_bytes().to_vec();
    let b = texto.as_bytes();
    let mut i = 0;

    // `blanquear` respeta los saltos de línea para no mover la numeración.
    let blanquear = |dst: &mut Vec<u8>, desde: usize, hasta: usize| {
        for c in dst.iter_mut().take(hasta).skip(desde) {
            if *c != b'\n' && *c != b'\r' { *c = b' '; }
        }
    };

    while i < b.len() {
        let c = b[i];
        // Comentario de línea: `#` en shell (donde no es operador) y en Python.
        if lenguaje.comentario_linea() == Some(b'#') && c == b'#' {
            let fin = b[i..].iter().position(|x| *x == b'\n').map_or(b.len(), |p| i + p);
            blanquear(&mut con, i, fin);
            blanquear(&mut cod, i, fin);
            i = fin;
            continue;
        }
        // Comentario de línea.
        if lenguaje.comentario_linea() == Some(b'/') && c == b'/' && b.get(i + 1) == Some(&b'/') {
            let fin = b[i..].iter().position(|x| *x == b'\n').map_or(b.len(), |p| i + p);
            blanquear(&mut con, i, fin);
            blanquear(&mut cod, i, fin);
            i = fin;
            continue;
        }
        // Comentario de bloque (todos los lenguajes del motor menos shell y Python, donde `/*`
        // no es comentario: en shell es un glob y en Python `#` es el único comentario).
        if !matches!(lenguaje, Lenguaje::Sh | Lenguaje::Py) && c == b'/' && b.get(i + 1) == Some(&b'*') {
            let fin = b[i + 2..].windows(2).position(|w| w == b"*/").map_or(b.len(), |p| i + 2 + p + 2);
            blanquear(&mut con, i, fin);
            blanquear(&mut cod, i, fin);
            i = fin;
            continue;
        }
        // Cadena cruda de Rust (`r"…"`, `r#"…"#`, `br##"…"##`): sus comillas internas no cierran.
        // Se mira antes que la comilla normal porque `r#"` contiene una `"` que no abre nada.
        if lenguaje == Lenguaje::Rust {
            if let Some(fin) = fin_de_cruda(b, i) {
                blanquear(&mut cod, i + 1, fin);
                i = fin;
                continue;
            }
        }
        // Un tiempo de vida de Rust (`&'a str`) no abre cadena: la `'` de `'a` cierra en la
        // siguiente `'`, que es código de verdad. Se distingue por la forma del literal de carácter.
        if lenguaje == Lenguaje::Rust && c == b'\'' && !es_caracter_rust(b, i) {
            i += 1;
            continue;
        }
        // Cadena triple de Python (`"""…"""` / `'''…'''`): cruza líneas y su interior no es código.
        // Se mira antes que la comilla normal porque la primera comilla de las tres abre la triple.
        if lenguaje == Lenguaje::Py
            && matches!(c, b'"' | b'\'')
            && b.get(i + 1) == Some(&c)
            && b.get(i + 2) == Some(&c)
        {
            let fin = fin_de_triple(b, i, c);
            blanquear(&mut cod, i + 3, fin.saturating_sub(3));
            i = fin;
            continue;
        }
        // Cadena: se conserva en `con` y se vacía en `cod`.
        if c == b'"' || c == b'\'' || (c == b'`' && matches!(lenguaje, Lenguaje::Ts | Lenguaje::Js)) {
            let fin = fin_de_cadena(b, i, c, lenguaje);
            blanquear(&mut cod, i + 1, fin.saturating_sub(1));
            i = fin;
            continue;
        }
        i += 1;
    }
    (a_texto(con), a_texto(cod))
}

/// Devuelve el desplazamiento posterior a la comilla de cierre (o el final del archivo).
fn fin_de_cadena(b: &[u8], ini: usize, comilla: u8, lenguaje: Lenguaje) -> usize {
    let mut i = ini + 1;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            c if c == comilla => return i + 1,
            // Una cadena sin cerrar muere en el salto de línea, salvo donde puede cruzar líneas:
            // la plantilla de TS/JS y la cadena normal de Rust (`"…\n…"` es legal).
            b'\n' if cierra_en_salto(comilla, lenguaje) => return i,
            _ => i += 1,
        }
    }
    b.len()
}

fn cierra_en_salto(comilla: u8, lenguaje: Lenguaje) -> bool {
    if comilla == b'`' && matches!(lenguaje, Lenguaje::Ts | Lenguaje::Js) { return false; }
    !(lenguaje == Lenguaje::Rust && comilla == b'"')
}

/// Fin de una cadena triple de Python (`"""…"""` o `'''…'''`): el desplazamiento posterior a las
/// tres comillas de cierre, o el final del archivo si no cierra. Un `\` escapa el carácter siguiente.
fn fin_de_triple(b: &[u8], ini: usize, comilla: u8) -> usize {
    let mut i = ini + 3;
    while i < b.len() {
        if b[i] == b'\\' { i += 2; continue; }
        if b[i] == comilla && b.get(i + 1) == Some(&comilla) && b.get(i + 2) == Some(&comilla) {
            return i + 3;
        }
        i += 1;
    }
    b.len()
}

/// Fin de una cadena cruda de Rust (`r"…"`, `r#"…"#`, `br##"…"##`), si `i` la empieza.
///
/// [por que hace falta] Sus comillas internas no cierran: sin esto, la primera `"` de dentro
/// terminaba la cadena y el resto se leía como código, con llaves y todo.
fn fin_de_cruda(b: &[u8], ini: usize) -> Option<usize> {
    // Un identificador que acabe en `r` (`bar"`) no abre una cruda.
    if ini > 0 && matches!(b[ini - 1], b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_') { return None; }
    let mut j = ini;
    if matches!(b[j], b'b' | b'c') { j += 1; }
    if b.get(j) != Some(&b'r') { return None; }
    j += 1;
    let mut almohadillas = 0;
    while b.get(j) == Some(&b'#') { almohadillas += 1; j += 1; }
    if b.get(j) != Some(&b'"') { return None; }
    let mut k = j + 1;
    while k < b.len() {
        if b[k] == b'"'
            && b.get(k + 1..k + 1 + almohadillas).is_some_and(|h| h.iter().all(|x| *x == b'#'))
        {
            return Some(k + 1 + almohadillas);
        }
        k += 1;
    }
    Some(b.len())
}

/// ¿Rust: esto es un literal de carácter y no el `'` de un tiempo de vida (`&'a str`)?
fn es_caracter_rust(b: &[u8], i: usize) -> bool {
    match b.get(i + 1) {
        // `'\n'`, `'\''`, `'\u{1F600}'`: el escape cierra en la comilla que lo sigue.
        Some(b'\\') => true,
        Some(_) => b.get(i + 2) == Some(&b'\''),
        None => false,
    }
}

fn a_texto(v: Vec<u8>) -> String { String::from_utf8_lossy(&v).into_owned() }

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_comentarios_no_alcanzan_a_las_cadenas() {
        let v = Vista::nueva(Lenguaje::Ts, "const a = \"// no es comentario\"; // sí\n".into());
        assert!(v.codigo.contains("const a"));
        assert_eq!(v.linea_de(10), 1);
    }

    #[test]
    fn la_cadena_de_rust_cruza_lineas() {
        // Un literal multi-línea es lo normal en una prueba: su contenido no es código.
        let v = Vista::nueva(Lenguaje::Rust, "let a = \"x\n{\n\"; fn b() {}\n".into());
        assert_eq!(v.codigo.lines().nth(1).map(str::trim), Some(""), "la llave de la cadena no es código");
        assert!(v.codigo.contains("fn b()"));
    }

    #[test]
    fn la_cadena_cruda_de_rust_conserva_sus_comillas() {
        let v = Vista::nueva(Lenguaje::Rust, "let p = r#\"a{b\"#;\nfn f() {}\n".into());
        assert!(!v.codigo.contains("{b"), "la comilla interna de la cruda no cierra la cadena");
        assert!(v.codigo.contains("fn f()"));
    }

    #[test]
    fn el_tiempo_de_vida_de_rust_no_abre_cadena() {
        let v = Vista::nueva(Lenguaje::Rust, "fn f<'a>(x: &'a str) -> char { let c = 'x'; c }\n".into());
        assert!(v.codigo.contains("str"), "la cadena no debe tragarse el resto de la firma");
        assert!(v.codigo.contains('{') && v.codigo.contains('}'));
    }

    #[test]
    fn la_plantilla_de_ts_cruza_lineas() {
        let v = Vista::nueva(Lenguaje::Ts, "const a = `x\n// dentro`; y\n".into());
        assert!(v.codigo.contains("y"), "el comentario de la plantilla debe seguir siendo cadena");
    }

    #[test]
    fn py_enmascara_comentarios_y_cadenas_triples() {
        let texto = "x = 1  # comentario\ns = \"# no es comentario\"\nd = \"\"\"\n# tampoco\nif x: {}\n\"\"\"\nif x:\n    pass\n";
        let v = Vista::nueva(Lenguaje::Py, texto.into());
        assert!(v.codigo.contains("x = 1"), "{}", v.codigo);
        assert!(!v.codigo.contains("comentario\ns"), "el comentario real se enmascara: {}", v.codigo);
        assert!(!v.codigo.contains("tampoco"), "la triple cruza lineas: {}", v.codigo);
        assert!(!v.codigo.contains("if x: {}"), "la cadena triple no es codigo: {}", v.codigo);
        assert!(v.codigo.contains("if x:\n    pass"), "{}", v.codigo);
        assert!(v.con_cadenas.contains("# no es comentario"), "la cadena normal sigue en con_cadenas");
    }

    #[test]
    fn py_no_trata_la_barra_asterisco_como_comentario() {
        let v = Vista::nueva(Lenguaje::Py, "x = a /* b\nif x:\n    pass\n".into());
        assert!(v.codigo.contains("a /* b"), "en Python `/*` no abre comentario: {}", v.codigo);
    }

    #[test]
    fn py_la_comilla_simple_no_cruza_lineas() {
        let v = Vista::nueva(Lenguaje::Py, "s = 'abc\ny = 2\n".into());
        assert!(v.codigo.contains("y = 2"), "una cadena sin cerrar muere en el salto: {}", v.codigo);
    }
}
