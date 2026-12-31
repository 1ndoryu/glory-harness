/*! Piezas compartidas por las reglas: regla de una regex, y utilidades de línea.

[por que una regex por regla y no un motor genérico] Casi todas las reglas son «una regex por
línea sobre la vista sin comentarios»; tenerlo en un tipo evita repetir el mismo `impl Regla`
treinta veces y deja cada archivo de regla en unas pocas líneas de intención.

`fancy-regex` está prohibido (invariante §3.4): solo `regex` y `LazyLock`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::vista::Vista;

/// Regla que busca un patrón en cada línea de `vista.codigo` (sin comentarios ni cadenas).
pub struct ReglaRegex {
    pub nombre: &'static str,
    pub familia: Familia,
    pub descripcion: &'static str,
    pub patron: LazyLock<Regex>,
    /// Si es `true`, no cuenta dentro de tests ni de `#[cfg(test)]`.
    pub solo_produccion: bool,
    pub mensaje: &'static str,
}

impl Regla for ReglaRegex {
    fn nombre(&self) -> &'static str { self.nombre }
    fn familia(&self) -> Familia { self.familia }
    fn descripcion(&self) -> &'static str { self.descripcion }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let estructura = vista.estructura(ruta);
        let mut salida = Vec::new();
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            if self.solo_produccion && estructura.en_test(i + 1) { continue; }
            if self.patron.is_match(linea) {
                salida.push(Hallazgo::nuevo(self.nombre, ruta, i + 1, self.mensaje));
            }
        }
        salida
    }
}

/// Un patrón de regla, compilado una sola vez.
pub type Patron = LazyLock<Option<Regex>>;

/// Compila el patrón de una regla.
///
/// [por que `Option` y no `panic!`] El workspace deniega `unwrap` y `panic!`. Un patrón estático
/// inválido es un fallo de programación: se avisa una vez al inicializar y la regla calla; los
/// fixtures de la regla lo delatan al primer test.
pub fn compilar(patron: &'static str) -> Option<Regex> {
    match Regex::new(patron) {
        Ok(r) => Some(r),
        Err(e) => {
            eprintln!("sentinela: patrón inválido {patron:?}: {e}");
            None
        }
    }
}

/// Supresión auditable: `// sentinela-ok(<regla>): <motivo>` en la línea o en la anterior.
///
/// Es la única vía legítima de callar un hallazgo, y exige motivo para que quede en el diff.
/// Nombres con los que el taller llamó a una regla antes de renombrarla.
///
/// [por que] `sentinela-ok(css-inline-prohibido)` no aparece en el código; el autor escribió la
/// supresión con el nombre viejo de glory-sentinel (`inline-style-prohibido`) y la línea seguía
/// reportada. Una supresión existente que no se reconoce es un falso positivo con firma.
pub(crate) fn alias_de(regla: &str) -> &'static [&'static str] {
    match regla {
        "css-inline-prohibido" => &["inline-style-prohibido", "cssInlineScript"],
        "css-clase-huerfana" => &["class-orphan", "clase-huerfana"],
        "any-explicito" => &["any-type-explicito"],
        "fetch-sin-timeout" => &["fetch-without-timeout"],
        // El taller declaró la supresión con el nombre viejo (sin `-rs`) y con `sentinel-disable-file`.
        "sqlx-query-sin-macro-rs" => &["sqlx-query-sin-macro", "sqlx-query-as-sin-macro"],
        _ => &[],
    }
}

/// SG-122: el resto tras `sentinela-ok(<regla>)` (con o sin `:`) debe tener 15+ caracteres utiles.
fn motivo_largo(texto: &str, etiqueta: &str) -> bool {
    match texto.find(etiqueta) {
        Some(p) => texto[p + etiqueta.len()..].trim_start_matches(':').trim().chars().count() >= 15,
        None => false,
    }
}

pub fn suprimida(ruta: &str, vista: &Vista, regla: &str, linea: usize) -> bool {
    let _ = ruta;
    // SG-122: las absolutas ignoran toda marca (sentinela-ok, legacy y disable-file).
    if crate::excepciones::es_absoluta(regla) { return false; }
    if desactivada_en_archivo(vista, regla) { return true; }
    if alias_de(regla).iter().any(|a| suprimida_por_nombre(vista, a, linea)) { return true; }
    // SG-70 REV-18: sin ninguna marca en las dos líneas candidatas no se aloca etiqueta alguna.
    let anterior = linea.saturating_sub(1);
    let hay_marcas = [linea, anterior].iter().any(|l| {
        *l > 0 && { let t = vista.texto_linea(*l); t.contains("sentinela-ok(") || t.contains("sentinel-disable") }
    });
    if !hay_marcas { return false; }
    let etiqueta = format!("sentinela-ok({regla})");
    // La sintaxis vieja de glory-sentinel sigue viva en el taller: `sentinel-disable path-join-…`
    // en la misma línea, o `sentinel-disable-next-line` en la anterior. Ignorarla reportaba
    // líneas que el autor ya había revisado y silenciado.
    let vieja_propia = format!("sentinel-disable {regla}");
    let vieja_anterior = format!("sentinel-disable-next-line {regla}");
    [linea, linea.saturating_sub(1)].iter().any(|l| {
        if *l == 0 { return false; }
        let texto = vista.texto_linea(*l);
        if *l == linea.saturating_sub(1) && texto.contains(&vieja_anterior) { return true; }
        if texto.contains(&vieja_propia) || texto.contains(&vieja_anterior) { return true; }
        motivo_largo(texto, &etiqueta)
    })
}

/// ¿El archivo entero declara la regla fuera? (`sentinel-disable-file <regla>`, cabecera).
///
/// [por que] La sintaxis vieja de glory-sentinel desactivaba una regla para todo el archivo desde
/// su primera línea, y el taller tiene decenas así (fixtures con SQL dinámico). Reconocer solo la
/// supresión por línea reportaba cada línea de esos archivos: un falso positivo con firma.
fn desactivada_en_archivo(vista: &Vista, regla: &str) -> bool {
    let nombres = std::iter::once(regla).chain(alias_de(regla).iter().copied());
    for l in 1..=12usize {
        let texto = vista.texto_linea(l);
        if !texto.contains("sentinel-disable-file") { continue; }
        if nombres.clone().any(|n| texto.contains(n)) { return true; }
    }
    false
}

/// ¿La regla (o su alias) está silenciada en la línea o en la anterior?
fn suprimida_por_nombre(vista: &Vista, nombre: &str, linea: usize) -> bool {
    // SG-70 REV-18: igual que en `suprimida`, las `format!` solo si hay alguna marca.
    let hay_marcas = [linea, linea.saturating_sub(1)].iter().any(|l| {
        *l > 0 && { let t = vista.texto_linea(*l); t.contains("sentinela-ok(") || t.contains("sentinel-disable") || t.contains("varsense-disable") }
    });
    if !hay_marcas { return false; }
    let ok = format!("sentinela-ok({nombre})");
    let viejas = [format!("sentinel-disable {nombre}"),
        format!("sentinel-disable-next-line {nombre}"), format!("varsense-disable {nombre}")];
    [linea, linea.saturating_sub(1)].iter().any(|l| {
        if *l == 0 { return false; }
        let texto = vista.texto_linea(*l);
        motivo_largo(texto, &ok) || viejas.iter().any(|p| texto.contains(p.as_str()))
    })
}

/// ¿La posición cae dentro de un literal de patrón (`r"…"` / `r#"…"#`)?
///
/// [por que] Una regla que busca SQL o shell ve su propio patrón: `compilar(r"(?i)select …")`
/// no es una consulta, es la definición de la regla. El prefijo `r` (raw) es el marcador fiable.
pub fn en_literal_de_patron(linea: &str, pos: usize) -> bool {
    let b = linea.as_bytes();
    let mut i = 0;
    while i < pos {
        let es_raw = b[i] == b'r'
            && b.get(i.wrapping_sub(1)).is_none_or(|c| !c.is_ascii_alphanumeric() && *c != b'_')
            && matches!(b.get(i + 1), Some(b'"') | Some(b'#'));
        if !es_raw { i += 1; continue; }
        let mut almillas = 0;
        let mut j = i + 1;
        while b.get(j) == Some(&b'#') { almillas += 1; j += 1; }
        // Apertura: `r"` o `r#"…"#`. Se busca el cierre con el mismo número de almohadillas.
        let cierre: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', almillas)).collect();
        j += 1;
        let mut fin = None;
        while j + cierre.len() <= b.len() {
            if b.get(j..j + cierre.len()) == Some(&cierre[..]) { fin = Some(j + cierre.len()); break; }
            j += 1;
        }
        match fin {
            // La posición está dentro del literal.
            Some(f) if pos < f => return true,
            Some(f) => i = f,
            None => return pos > i,
        }
    }
    false
}

/// ¿La línea define un patrón (`apoyo::compilar(r"…")`)? Esa línea nunca es código infractor.
///
/// [por que central] Una regla cuyo patrón contiene el texto de otra (`part\.content_type`,
/// `headers\(\)`) se dispararía contra su propia definición y la autovigilancia la vería como
/// deuda. Detectar el literal raw aquí evita parchear regla por regla.
pub fn es_definicion_de_patron(linea: &str) -> bool {
    linea.contains("compilar(r")
}

/// Dónde cae un byte del original según las dos vistas enmascaradas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zona {
    /// Código de verdad (ni comentario ni cadena).
    Codigo,
    Comentario,
    Cadena,
}

/// Clasifica un desplazamiento de bytes del original.
///
/// [por que sirve] `con_cadenas` conserva las cadenas y borra los comentarios; `codigo` borra
/// ambas. Con las dos se distingue sin una tercera copia del archivo: si `con_cadenas` está en
/// blanco era comentario; si `codigo` está en blanco pero `con_cadenas` no, era cadena.
pub fn zona(vista: &Vista, pos: usize) -> Zona {
    let con = vista.con_cadenas.as_bytes().get(pos).copied().unwrap_or(b' ');
    let cod = vista.codigo.as_bytes().get(pos).copied().unwrap_or(b' ');
    if con == b' ' || con == b'\n' || con == b'\r' {
        Zona::Comentario
    } else if cod == b' ' || cod == b'\n' || cod == b'\r' {
        Zona::Cadena
    } else {
        Zona::Codigo
    }
}

/// Las líneas de `vista.codigo`: casi todas las reglas de TS/React recorren con índice.
pub fn lineas_codigo(vista: &Vista) -> Vec<&str> {
    vista.codigo.split('\n').collect()
}

/// Índice de la línea donde se cierra el bloque que se abre en `desde`, contando llaves.
///
/// [por que sobre `codigo`] Las llaves dentro de cadenas ya están en blanco; si se contara sobre
/// el original, un `"{"` en un mensaje descuadraría el bloque y la regla miraría otra función.
pub fn fin_de_bloque(lineas: &[&str], desde: usize) -> Option<usize> {
    let mut nivel = 0i32;
    for (i, linea) in lineas.iter().enumerate().skip(desde) {
        nivel += linea.bytes().filter(|b| *b == b'{').count() as i32;
        nivel -= linea.bytes().filter(|b| *b == b'}').count() as i32;
        if nivel <= 0 && i >= desde && linea.contains('}') { return Some(i); }
    }
    None
}

/// Índice de la línea donde se cierra el paréntesis abierto en `desde` (llamadas partidas).
///
/// [por que aparte de `fin_de_bloque`] Una llamada como `fetch(\n  url,\n  opciones,\n)` no abre
/// llaves; contar llaves devolvería la misma línea y la regla no vería los argumentos reales.
pub fn fin_de_llamada(lineas: &[&str], desde: usize) -> Option<usize> {
    let mut nivel = 0i32;
    for (i, linea) in lineas.iter().enumerate().skip(desde) {
        nivel += linea.bytes().filter(|b| *b == b'(').count() as i32;
        nivel -= linea.bytes().filter(|b| *b == b')').count() as i32;
        if nivel <= 0 && linea.contains(')') { return Some(i); }
        // Tope: una llamada no razonable se corta para no recorrer el archivo entero.
        if i - desde > 12 { return Some(i); }
    }
    None
}

/// ¿Alguna línea de `[desde, hasta]` (índices, inclusivo) cumple el patrón?
pub fn alguna(lineas: &[&str], desde: usize, hasta: usize, patron: &Regex) -> bool {
    lineas.iter().enumerate()
        .filter(|(i, _)| *i >= desde && *i <= hasta)
        .any(|(_, l)| patron.is_match(l))
}

/// Describe un tramo de código para el mensaje, acotado para no inundar la salida.
pub fn recortar(texto: &str, max: usize) -> String {
    let limpio = texto.trim();
    match limpio.char_indices().nth(max) {
        Some((corte, _)) => format!("{}…", limpio.get(..corte).unwrap_or(limpio)),
        None => limpio.to_owned(),
    }
}

/// [SG-213] Cabecera de un `except` de Python: indentación del `except` y texto tras los dos puntos.
pub struct ExceptPy<'a> {
    pub indent: usize,
    pub resto: &'a str,
}

/// Reconoce la línea que abre un `except` de Python (`except:`, `except X:`, `except X as e:`,
/// `except* X:`). Devuelve su indentación y lo que sigue a los dos puntos (cuerpo en la misma línea).
pub fn except_py(linea: &str) -> Option<ExceptPy<'_>> {
    let t = linea.trim_start();
    let resto = t.strip_prefix("except")?;
    // `except` es palabra clave: lo que sigue es `:` (sin tipo), espacio o `*` (except*).
    let primero = resto.chars().next()?;
    if !(primero == ':' || primero.is_whitespace() || primero == '*') { return None; }
    let dos_puntos = resto.find(':')?;
    Some(ExceptPy {
        indent: crate::estructura::indentacion(linea),
        resto: resto.get(dos_puntos + 1..).unwrap_or(""),
    })
}

/// [SG-213] Líneas del cuerpo de un bloque Python que empieza en `lineas[i]`: las siguientes con
/// indentación mayor que `indent`, saltando las vacías. Devuelve `(línea 1-based, texto)`.
pub fn cuerpo_py<'a>(lineas: &[&'a str], i: usize, indent: usize) -> Vec<(usize, &'a str)> {
    let mut salida = Vec::new();
    for (j, texto) in lineas.iter().enumerate().skip(i + 1) {
        if texto.trim().is_empty() { continue; }
        if crate::estructura::indentacion(texto) <= indent { break; }
        salida.push((j + 1, *texto));
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_supresion_exige_motivo() {
        let v = Vista::nueva(crate::lenguaje::Lenguaje::Rust, "x // sentinela-ok(a) : porque\ny\n".into());
        assert!(!suprimida("r.rs", &v, "a", 1), "SG-122: motivo de 6 caracteres no alcanza");
        let largo = Vista::nueva(crate::lenguaje::Lenguaje::Rust, "x // sentinela-ok(a): porque el motivo es suficientemente largo\ny\n".into());
        assert!(suprimida("r.rs", &largo, "a", 1));
        let v2 = Vista::nueva(crate::lenguaje::Lenguaje::Rust, "x // sentinela-ok(a)\ny\n".into());
        assert!(!suprimida("r.rs", &v2, "a", 1));
    }

    /// SG-122: una absoluta ignora sentinela-ok (aun con motivo largo), legacy y disable-file.
    #[test]
    fn sg122_absoluta_ignora_toda_marca() {
        let v = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "x // sentinela-ok(secreto-hardcodeado): porque el motivo es suficientemente largo\ny\n".into());
        assert!(!suprimida("r.rs", &v, "secreto-hardcodeado", 1));
        let legado = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "x // sentinel-disable secreto-hardcodeado\ny\n".into());
        assert!(!suprimida("r.rs", &legado, "secreto-hardcodeado", 1));
        let archivo = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "/* sentinel-disable-file secreto-hardcodeado */\nx\n".into());
        assert!(!suprimida("r.rs", &archivo, "secreto-hardcodeado", 2));
        assert!(crate::excepciones::es_absoluta("eval-en-codigo"));
        assert!(crate::excepciones::es_absoluta("permisos-inseguros-shell"));
        assert!(!crate::excepciones::es_absoluta("sql-interpolado"), "en linea si admite motivo auditado");
    }

    /// La sintaxis vieja de glory-sentinel y el alias del nombre silencian igual que la propia.
    #[test]
    fn la_sintaxis_vieja_y_el_alias_silencian() {
        let regla = "path-join-sin-canonicalize";
        let misma = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "x(); // sentinel-disable path-join-sin-canonicalize\ny\n".into());
        assert!(suprimida("r.rs", &misma, regla, 1));
        let anterior = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "// sentinel-disable-next-line path-join-sin-canonicalize\nx();\ny\n".into());
        assert!(suprimida("r.rs", &anterior, regla, 2));
        let alias = Vista::nueva(crate::lenguaje::Lenguaje::Css,
            "a { color: red } // sentinel-disable inline-style-prohibido\n".into());
        assert!(suprimida("a.css", &alias, "css-inline-prohibido", 1));
        // La supresión de otra regla no calla esta.
        assert!(!suprimida("r.rs", &misma, "n-plus-1-query", 1));
    }

    /// `sentinel-disable-file` en la cabecera calla la regla en todo el archivo, con su alias viejo.
    #[test]
    fn la_desactivacion_de_archivo_calla_todas_sus_lineas() {
        let vista = Vista::nueva(crate::lenguaje::Lenguaje::Rust,
            "/* sentinel-disable-file sqlx-query-sin-macro sqlx-query-as-sin-macro: fixtures */\nfn a() {}\nfn b() {}\n".into());
        assert!(suprimida("f.rs", &vista, "sqlx-query-sin-macro-rs", 2));
        assert!(suprimida("f.rs", &vista, "sqlx-query-sin-macro-rs", 3));
        // Otra regla del mismo archivo no queda callada.
        assert!(!suprimida("f.rs", &vista, "funcion-larga", 2));
    }
}
