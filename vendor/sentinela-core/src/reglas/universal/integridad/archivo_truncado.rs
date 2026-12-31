/*! `archivo-truncado`: el archivo quedó cortado a mitad de escritura.

[por que existe] Un write que se corta (límite de salida, timeout, crash) deja un archivo que no
compila o no parsea, y el agente lo da por bueno y sigue. La señal es inequívoca: un JSON que
termina antes de tiempo, o llaves, cadenas o comentarios que quedan abiertos al final.

[por que excluye .jsx/.tsx/CSS/YAML/TOML] JSX y TSX mezclan texto y etiquetas con reglas que un
escáner de llaves no puede juzgar; CSS, YAML y TOML tienen comillas y llaves con reglas propias
que no son las del lenguaje fuente.

[por que >256 KiB no] Un archivo enorme es un volcado o algo generado, no un write cortado.

[por que es regla de árbol] Python, Go y JSON no son lenguajes del motor léxico: la regla recorre
el árbol por su cuenta, como `higiene-cargo` con los `Cargo.toml`.
*/

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::hallazgo::Hallazgo;

pub const NOMBRE: &str = "archivo-truncado";
/// Por encima de este tamaño el archivo es un volcado o algo generado, no un write cortado.
pub const LIMITE_BYTES: u64 = 256 * 1024;

/// Lenguaje del escáner. Lo que no esté aquí (`.tsx`, `.jsx`, `.css`, `.yaml`, `.toml`…) no se mira.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Clase {
    Rust,
    Ts,
    Js,
    Py,
    Go,
    Json,
}

fn clase(ruta: &Path) -> Option<Clase> {
    let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" => Some(Clase::Rust),
        "ts" | "mts" | "cts" => Some(Clase::Ts),
        "js" | "mjs" | "cjs" => Some(Clase::Js),
        "py" => Some(Clase::Py),
        "go" => Some(Clase::Go),
        "json" => Some(Clase::Json),
        _ => None,
    }
}

/// Hallazgos en las `rutas` dadas y, en pasada completa, también en el resto del árbol.
pub fn hallazgos(raiz: &Path, rutas: &[String], completa: bool) -> Vec<Hallazgo> {
    let Ok(base) = raiz.canonicalize() else { return Vec::new() };
    let mut candidatos: BTreeSet<PathBuf> = BTreeSet::new();
    for r in rutas {
        if let Some(abs) = dentro(&base, r) {
            if clase(&abs).is_some() {
                candidatos.insert(abs);
            }
        }
    }
    if completa {
        candidatos.extend(recorrer(&base));
    }
    let mut salida = Vec::new();
    for abs in candidatos {
        let Ok(rel) = abs.strip_prefix(&base) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        if let Some(h) = revisar(&rel, &abs) {
            salida.push(h);
        }
    }
    salida
}

/// Ruta relativa resuelta dentro de la raíz: un `../..` no sale del repo.
fn dentro(base: &Path, r: &str) -> Option<PathBuf> {
    let pedida = PathBuf::from(r);
    let absoluta = if pedida.is_absolute() { pedida } else { base.join(pedida) };
    let absoluta = absoluta.canonicalize().ok()?;
    absoluta.starts_with(base).then_some(absoluta)
}

/// Archivos candidatos del árbol, sin dependencias, salidas de build ni testigos.
fn recorrer(base: &Path) -> Vec<PathBuf> {
    let mut rutas = Vec::new();
    let caminata = WalkBuilder::new(base)
        .hidden(false)
        .git_ignore(true)
        .filter_entry(|e| e.depth() == 0 || !crate::descubrir::es_tecnico(e.path()))
        .build();
    for entrada in caminata.flatten() {
        if entrada.file_type().is_some_and(|t| t.is_file()) && clase(entrada.path()).is_some() {
            rutas.push(entrada.path().to_path_buf());
        }
    }
    rutas.sort();
    rutas
}

fn revisar(rel: &str, abs: &Path) -> Option<Hallazgo> {
    let bytes = std::fs::metadata(abs).ok()?.len();
    if bytes == 0 || bytes > LIMITE_BYTES {
        return None;
    }
    let texto = std::fs::read_to_string(abs).ok()?;
    let clase = clase(abs)?;
    if clase == Clase::Json {
        return json_cortado(rel, &texto);
    }
    let problema = Escaner::nuevo(clase, &texto).recorrer()?;
    Some(Hallazgo::nuevo(NOMBRE, rel, problema.linea, problema.mensaje))
}

/// JSON que termina antes de tiempo. Un JSONC con comentarios da error de sintaxis, no de fin de
/// archivo: solo el corte a mitad de escritura acaba sin cerrar.
fn json_cortado(rel: &str, texto: &str) -> Option<Hallazgo> {
    if texto.trim().is_empty() {
        return None;
    }
    let error = serde_json::from_str::<serde_json::Value>(texto).err()?;
    if error.classify() != serde_json::error::Category::Eof {
        return None;
    }
    Some(Hallazgo::nuevo(NOMBRE, rel, error.line(), format!("archivo cortado: JSON inválido ({error})")))
}

struct Problema {
    linea: usize,
    mensaje: String,
}

/// Resultado de mirar una posición: no era una cadena, se consumió una cadena, o quedó abierta.
enum Paso {
    Nada,
    Avanza,
    Rota(Problema),
}

struct Escaner<'a> {
    b: &'a [u8],
    clase: Clase,
    i: usize,
    linea: usize,
    pila: Vec<usize>,
    bloque: Option<usize>,
    bloque_prof: usize,
}

impl<'a> Escaner<'a> {
    fn nuevo(clase: Clase, texto: &'a str) -> Self {
        Self { b: texto.as_bytes(), clase, i: 0, linea: 1, pila: Vec::new(), bloque: None, bloque_prof: 0 }
    }

    fn recorrer(mut self) -> Option<Problema> {
        while self.i < self.b.len() {
            let c = self.b[self.i];
            if c == b'\n' {
                self.linea += 1;
                self.i += 1;
                continue;
            }
            if self.bloque.is_some() {
                self.seguir_bloque();
                continue;
            }
            if self.abre_comentario_linea() {
                self.saltar_linea();
                continue;
            }
            if self.clase != Clase::Py && c == b'/' && self.siguiente() == Some(b'*') {
                self.bloque = Some(self.linea);
                self.bloque_prof = 0;
                self.i += 2;
                continue;
            }
            match self.cadena() {
                Paso::Rota(p) => return Some(p),
                Paso::Avanza => continue,
                Paso::Nada => {}
            }
            self.llave(c);
        }
        self.al_final()
    }

    fn llave(&mut self, c: u8) {
        match c {
            b'{' => self.pila.push(self.linea),
            b'}' => {
                self.pila.pop();
            }
            _ => {}
        }
        self.i += 1;
    }

    fn siguiente(&self) -> Option<u8> {
        self.b.get(self.i + 1).copied()
    }

    fn abre_comentario_linea(&self) -> bool {
        match self.clase {
            Clase::Py => self.b[self.i] == b'#',
            _ => self.b[self.i] == b'/' && self.siguiente() == Some(b'/'),
        }
    }

    fn saltar_linea(&mut self) {
        while self.i < self.b.len() && self.b[self.i] != b'\n' {
            self.i += 1;
        }
    }

    /// Dentro de un comentario de bloque: en Rust anida, en el resto cierra con el primero `*/`.
    fn seguir_bloque(&mut self) {
        let c = self.b[self.i];
        if self.clase == Clase::Rust && c == b'/' && self.siguiente() == Some(b'*') {
            self.bloque_prof += 1;
            self.i += 2;
            return;
        }
        if c == b'*' && self.siguiente() == Some(b'/') {
            if self.bloque_prof > 0 {
                self.bloque_prof -= 1;
            } else {
                self.bloque = None;
            }
            self.i += 2;
            return;
        }
        self.i += 1;
    }

    fn avanzar_a(&mut self, fin: usize) {
        let fin = fin.min(self.b.len());
        for k in self.i..fin {
            if self.b[k] == b'\n' {
                self.linea += 1;
            }
        }
        self.i = fin;
    }

    fn rota(&self, linea: usize, que: &str) -> Paso {
        Paso::Rota(Problema { linea, mensaje: format!("archivo cortado: {que}") })
    }

    fn al_final(&self) -> Option<Problema> {
        if let Some(linea) = self.bloque {
            return Some(Problema { linea, mensaje: "archivo cortado: comentario de bloque sin cerrar".to_owned() });
        }
        let &linea = self.pila.last()?;
        Some(Problema { linea, mensaje: format!("archivo cortado: {} llave(s) sin cerrar", self.pila.len()) })
    }

    fn cadena(&mut self) -> Paso {
        let c = self.b[self.i];
        match self.clase {
            Clase::Rust => self.cadena_rust(c),
            Clase::Ts | Clase::Js => self.cadena_js(c),
            Clase::Py => self.cadena_py(c),
            Clase::Go => self.cadena_go(c),
            Clase::Json => Paso::Nada,
        }
    }

    fn cadena_rust(&mut self, c: u8) -> Paso {
        if let Some((fin, cerrada)) = cruda_rust(self.b, self.i) {
            return self.cerrar(fin, cerrada, "cadena cruda sin cerrar");
        }
        if c == b'"' {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, b'"', true, true);
            return self.cerrar(fin, cerrada, "cadena sin cerrar");
        }
        // Un tiempo de vida (`&'a str`) no abre cadena: solo el literal de carácter.
        if c == b'\'' && es_caracter_rust(self.b, self.i) {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, b'\'', false, true);
            if cerrada {
                self.avanzar_a(fin);
                return Paso::Avanza;
            }
        }
        Paso::Nada
    }

    fn cadena_js(&mut self, c: u8) -> Paso {
        if c == b'"' || c == b'\'' {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, c, false, true);
            return self.cerrar(fin, cerrada, "cadena sin cerrar");
        }
        if c == b'`' {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, b'`', true, true);
            return self.cerrar(fin, cerrada, "plantilla sin cerrar");
        }
        if c == b'/' && abre_regex(self.b, self.i) {
            if let Some(fin) = fin_de_regex(self.b, self.i) {
                self.avanzar_a(fin);
                return Paso::Avanza;
            }
        }
        Paso::Nada
    }

    fn cadena_py(&mut self, c: u8) -> Paso {
        if c != b'"' && c != b'\'' {
            return Paso::Nada;
        }
        let triple = self.b.get(self.i + 1) == Some(&c) && self.b.get(self.i + 2) == Some(&c);
        let (fin, cerrada) = if triple {
            fin_de_triple(self.b, self.i, c)
        } else {
            fin_de_cadena(self.b, self.i, c, false, true)
        };
        self.cerrar(fin, cerrada, if triple { "cadena triple sin cerrar" } else { "cadena sin cerrar" })
    }

    fn cadena_go(&mut self, c: u8) -> Paso {
        if c == b'"' || c == b'\'' {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, c, false, true);
            return self.cerrar(fin, cerrada, "cadena sin cerrar");
        }
        // La cadena cruda de Go (entre acentos graves) no tiene escapes.
        if c == b'`' {
            let (fin, cerrada) = fin_de_cadena(self.b, self.i, b'`', true, false);
            return self.cerrar(fin, cerrada, "cadena cruda sin cerrar");
        }
        Paso::Nada
    }

    fn cerrar(&mut self, fin: usize, cerrada: bool, que: &str) -> Paso {
        if !cerrada {
            return self.rota(self.linea, que);
        }
        self.avanzar_a(fin);
        Paso::Avanza
    }
}

/// Fin de una cadena: `(fin, cerrada)`. Sin `multilinea` muere en el salto de línea.
fn fin_de_cadena(b: &[u8], ini: usize, comilla: u8, multilinea: bool, escapes: bool) -> (usize, bool) {
    let mut k = ini + 1;
    while k < b.len() {
        let c = b[k];
        if escapes && c == b'\\' {
            k += 2;
            continue;
        }
        if c == comilla {
            return (k + 1, true);
        }
        if c == b'\n' && !multilinea {
            return (k, false);
        }
        k += 1;
    }
    (b.len(), false)
}

/// Fin de una cadena triple de Python (`"""…"""` o `'''…'''`).
fn fin_de_triple(b: &[u8], ini: usize, q: u8) -> (usize, bool) {
    let mut k = ini + 3;
    while k + 2 < b.len() {
        if b[k] == b'\\' {
            k += 2;
            continue;
        }
        if b[k] == q && b[k + 1] == q && b[k + 2] == q {
            return (k + 3, true);
        }
        k += 1;
    }
    (b.len(), false)
}

/// Cadena cruda de Rust (`r"…"`, `r#"…"#`, `br##"…"##`): sus comillas internas no cierran.
fn cruda_rust(b: &[u8], ini: usize) -> Option<(usize, bool)> {
    if ini > 0 && matches!(b[ini - 1], b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_') {
        return None;
    }
    let mut j = ini;
    if matches!(b[j], b'b' | b'c') {
        j += 1;
    }
    if b.get(j) != Some(&b'r') {
        return None;
    }
    j += 1;
    let mut almohadillas = 0;
    while b.get(j) == Some(&b'#') {
        almohadillas += 1;
        j += 1;
    }
    if b.get(j) != Some(&b'"') {
        return None;
    }
    let mut k = j + 1;
    while k < b.len() {
        if b[k] == b'"' && b.get(k + 1..k + 1 + almohadillas).is_some_and(|h| h.iter().all(|x| *x == b'#')) {
            return Some((k + 1 + almohadillas, true));
        }
        k += 1;
    }
    Some((b.len(), false))
}

/// ¿Rust: esto es un literal de carácter y no el `'` de un tiempo de vida (`&'a str`)?
fn es_caracter_rust(b: &[u8], i: usize) -> bool {
    match b.get(i + 1) {
        Some(b'\\') => true,
        Some(_) => b.get(i + 2) == Some(&b'\''),
        None => false,
    }
}

/// ¿La `/` abre una expresión regular? Tras operador o apertura sí; tras identificador, número o
/// cierre es una división. Tras palabra clave que espera expresión (`return /re/`) también abre:
/// manda la palabra, no la letra anterior (SG-200: la regex de `nombreCrateWasm` en plugin-base).
fn abre_regex(b: &[u8], i: usize) -> bool {
    let mut j = i;
    while j > 0 {
        j -= 1;
        let c = b[j];
        if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' { continue; }
        if c.is_ascii_alphanumeric() || c == b'_' || c == b'$' { return palabra_abre_regex(b, j); }
        return matches!(
            c,
            b'(' | b',' | b'=' | b':' | b'[' | b'!' | b'&' | b'|' | b'?' | b'{' | b'}' | b';' | b'+' | b'-'
                | b'*' | b'%' | b'<' | b'>' | b'~' | b'^'
        );
    }
    true
}

/// Palabra completa que acaba en `fin`: ¿es una palabra clave que espera una expresión?
fn palabra_abre_regex(b: &[u8], fin: usize) -> bool {
    let mut ini = fin;
    while ini > 0 && (b[ini - 1].is_ascii_alphanumeric() || b[ini - 1] == b'_' || b[ini - 1] == b'$') { ini -= 1; }
    let palabra = std::str::from_utf8(&b[ini..=fin]).unwrap_or("");
    const CLAVES: [&str; 16] = ["return", "typeof", "case", "in", "of", "delete", "void", "instanceof", "new", "throw", "do", "else", "yield", "await", "export", "default"];
    CLAVES.contains(&palabra)
}

/// Fin de una regex (`/…/flags`), o `None` si la línea acaba antes: entonces era una división.
fn fin_de_regex(b: &[u8], ini: usize) -> Option<usize> {
    let mut k = ini + 1;
    let mut en_clase = false;
    while k < b.len() {
        let c = b[k];
        if c == b'\n' {
            return None;
        }
        if c == b'\\' {
            k += 2;
            continue;
        }
        if c == b'[' {
            en_clase = true;
        } else if c == b']' {
            en_clase = false;
        } else if c == b'/' && !en_clase {
            return Some(k + 1);
        }
        k += 1;
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn problema(clase: Clase, texto: &str) -> Option<Problema> {
        Escaner::nuevo(clase, texto).recorrer()
    }

    #[test]
    fn rust_abierto_se_detecta_y_el_valido_calla() {
        let roto = problema(Clase::Rust, "fn a() {\n    let x = 1;\n").unwrap_or(Problema { linea: 0, mensaje: String::new() });
        assert_eq!(roto.linea, 1, "la llave abierta está en la línea 1");
        assert!(roto.mensaje.contains("llave"), "{}", roto.mensaje);
        assert!(problema(Clase::Rust, "fn a() {\n    let s = \"abc\n}\n").is_some(), "cadena sin cerrar");
        assert!(problema(Clase::Rust, "/* nota\nfn a() {}\n").is_some(), "comentario sin cerrar");
        assert!(problema(Clase::Rust, "fn a<'a>(x: &'a str) -> char { let c = '{'; let r = r#\"{\"#; c }\n").is_none());
        assert!(problema(Clase::Rust, "/* a /* b */ */\nfn a() {}\n").is_none(), "el comentario de Rust anida");
    }

    #[test]
    fn ts_y_js_distinguen_regex_de_comentario() {
        assert!(problema(Clase::Ts, "const a = \"x;\n").is_some(), "cadena sin cerrar");
        assert!(problema(Clase::Ts, "const a = `x\n").is_some(), "plantilla sin cerrar");
        assert!(problema(Clase::Ts, "const re = /[\"{]/g;\nconst b = 1;\n").is_none(), "la regex no abre cadena");
        assert!(problema(Clase::Js, "function f() {\n  return 1;\n").is_some(), "llave sin cerrar");
        assert!(problema(Clase::Js, "const x = a / b;\nconst y = { a: 1 };\n").is_none());
        // SG-200: regex tras `return` con comillas dentro (caso de `nombreCrateWasm` en plugin-base).
        let regex = "function f(toml) {\n  return /\\[package\\][^\\[]*?name\\s*=\\s*\"([^\"]+)\"/s.exec(toml)?.[1] ?? `x`;\n}\n";
        assert!(problema(Clase::Js, regex).is_none(), "la regex tras return no abre cadena");
        assert!(problema(Clase::Ts, "const n = total / 2;\nconst y = { a: 1 };\n").is_none(), "tras número es división");
    }

    #[test]
    fn python_y_go_cubren_triples_y_crudas() {
        assert!(problema(Clase::Py, "x = \"\"\"doc\nsin cerrar\n").is_some(), "triple sin cerrar");
        assert!(problema(Clase::Py, "x = 'abc\n").is_some(), "cadena sin cerrar");
        assert!(problema(Clase::Py, "def f():\n    return {'a': 1}  # ok\n").is_none());
        assert!(problema(Clase::Go, "var s = `abc\n").is_some(), "cruda sin cerrar");
        assert!(problema(Clase::Go, "func f() {\n").is_some(), "llave sin cerrar");
        assert!(problema(Clase::Go, "func f() { s := `a{b`; _ = s }\n").is_none());
    }

    #[test]
    fn json_solo_corta_cuando_termina_antes() {
        assert!(json_cortado("a.json", "{\"a\": 1, \"b\": [1, 2").is_some(), "JSON cortado");
        assert!(json_cortado("a.json", "{\"a\": 1}").is_none(), "JSON válido");
        assert!(json_cortado("tsconfig.json", "{\n  // comentario JSONC\n  \"a\": 1\n}\n").is_none(), "JSONC no es un corte");
        assert!(json_cortado("a.json", "   ").is_none(), "vacío no es corte");
    }

    #[test]
    fn la_clase_excluye_lo_que_no_se_puede_juzgar() {
        assert_eq!(clase(Path::new("a/b.rs")), Some(Clase::Rust));
        assert_eq!(clase(Path::new("a/b.py")), Some(Clase::Py));
        assert_eq!(clase(Path::new("a/b.json")), Some(Clase::Json));
        for excluido in ["a.tsx", "a.jsx", "a.css", "a.yaml", "a.yml", "a.toml", "a.md"] {
            assert_eq!(clase(Path::new(excluido)), None, "{excluido} no se revisa");
        }
    }
}
