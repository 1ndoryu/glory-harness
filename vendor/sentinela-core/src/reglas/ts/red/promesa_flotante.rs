/*! `promesa-flotante`: una función `async` del archivo llamada como sentencia suelta.

[por que importa] El rechazo de una promesa que nadie espera ni encadena se pierde: el usuario ve
una pantalla sin datos y el log no dice nada. Es el `no-floating-promises` de los linters con
tipos, aquí en versión sintáctica: solo se marcan llamadas a funciones `async` declaradas en el
mismo archivo (`async function f`, `const f = async …`) que abren la sentencia y no llevan
`await`, `return`, `void` ni cadena `.then`/`.catch`/`.finally`.

[por que tan estrecho] Sin tipos no se sabe si `fetch` o una función importada devuelven promesa;
marcar toda llamada daría falsos positivos. Se exige que la sentencia empiece por la llamada para
no tocar `console.log(f())` ni `const p = f()` (ahí la promesa sí se usa). */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Declaración `async function nombre(`.
static DECL_FUNCION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"async\s+function\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*(?:<[^>]*>)?\s*\(")
});
/// Declaración `const nombre = async …` (flecha o función).
static DECL_ASIGNADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?:const|let|var)\s+([A-Za-z_$][A-Za-z0-9_$]*)\s*(?::[^=]+)?=\s*async\b")
});
/// Cadena que ya maneja la promesa: `.then`, `.catch` o `.finally`.
static ENCADENA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(then|catch|finally)\s*\(")
});

/// Nombres de funciones `async` declaradas en el archivo, sin repetir.
fn nombres_async(lineas: &[&str], decl_funcion: &Regex, decl_asignada: &Regex) -> Vec<String> {
    let mut nombres: Vec<String> = Vec::new();
    for linea in lineas {
        for re in [decl_funcion, decl_asignada] {
            for c in re.captures_iter(linea) {
                let Some(m) = c.get(1) else { continue };
                let n = m.as_str().to_owned();
                if !nombres.contains(&n) { nombres.push(n); }
            }
        }
    }
    nombres
}

/// ¿La línea abre con una llamada a `nombre`? Devuelve el nombre si sí.
fn llamada_al_inicio<'a>(linea: &str, nombres: &'a [String]) -> Option<&'a str> {
    let t = linea.trim_start();
    for n in nombres {
        let Some(resto) = t.strip_prefix(n.as_str()) else { continue };
        let resto = resto.trim_start();
        let tras_generico = resto.strip_prefix('<').and_then(|r| r.find('>').map(|p| &r[p + 1..])).map(str::trim_start);
        let tras = if resto.starts_with('(') { Some(resto) } else { tras_generico };
        if tras.is_some_and(|r| r.starts_with('(')) { return Some(n.as_str()); }
    }
    None
}

/// ¿La promesa se usa en una expresión en vez de quedar suelta? `cargar(x) && y`, `cargar(x),`, `cargar(x).length`…
fn en_expresion(resto: &str) -> bool {
    let r = resto.trim_start();
    if r.starts_with("as ") { return true; }
    r.starts_with("&&") || r.starts_with("||") || r.starts_with('?') || r.starts_with('+')
        || r.starts_with('-') || r.starts_with('*') || r.starts_with('/') || r.starts_with(',')
        || r.starts_with(')') || r.starts_with(']') || r.starts_with('}') || r.starts_with('.')
        || r.starts_with('(') || r.starts_with(':')
}

/// Texto que sigue al paréntesis que cierra la primera llamada de la línea.
fn tras_la_llamada(linea: &str) -> &str {
    let Some(abre) = linea.find('(') else { return "" };
    let mut nivel = 0i32;
    for (pos, c) in linea.char_indices().skip_while(|(p, _)| *p < abre) {
        match c {
            '(' => nivel += 1,
            ')' => {
                nivel -= 1;
                if nivel == 0 { return &linea[pos + 1..]; }
            }
            _ => {}
        }
    }
    ""
}

/// `.then`/`.catch`/`.finally` en la llamada o en la línea siguiente que abre con punto: ya se maneja
/// (las cadenas `.then` sin `catch` las juzga `promise-sin-catch`).
fn cadena_cubierta(lineas: &[&str], i: usize, hasta: usize, encadena: &Regex) -> bool {
    if apoyo::alguna(lineas, i, hasta, encadena) { return true; }
    let Some(sig) = lineas.get(hasta + 1) else { return false };
    let s = sig.trim_start();
    s.starts_with('.') && encadena.is_match(s)
}

pub struct PromesaFlotante;

impl Regla for PromesaFlotante {
    fn nombre(&self) -> &'static str { "promesa-flotante" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Llama a una función `async` del archivo sin `await` ni `.catch`" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(decl_funcion), Some(decl_asignada), Some(encadena)) =
            (DECL_FUNCION.as_ref(), DECL_ASIGNADA.as_ref(), ENCADENA.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let nombres = nombres_async(&lineas, decl_funcion, decl_asignada);
        if nombres.is_empty() { return Vec::new(); }
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) { continue; }
            let Some(nombre) = llamada_al_inicio(linea, &nombres) else { continue };
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let hasta = apoyo::fin_de_llamada(&lineas, i).unwrap_or(i);
            if cadena_cubierta(&lineas, i, hasta, encadena) { continue; }
            if hasta == i && en_expresion(tras_la_llamada(linea)) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                format!("`{nombre}()` es async y su promesa queda flotante; espera con `await` o maneja el rechazo")));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuenta(texto: &str) -> usize {
        PromesaFlotante.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Llamada suelta a una función `async` del archivo: avisa (función y flecha).
    #[test]
    fn v150_llamada_suelta_a_async_del_archivo() {
        let malo = "async function cargar(url: string) {\n  await Promise.resolve(url);\n}\nfunction iniciar() {\n  cargar('/api');\n}\n";
        assert_eq!(cuenta(malo), 1);
        let flecha = "const cargar = async (url: string) => { await Promise.resolve(url); };\ncargar('/api');\n";
        assert_eq!(cuenta(flecha), 1);
    }

    /// Esperada, encadenada, asignada o de otro archivo: calla (cero falsos positivos).
    #[test]
    fn v150_esperada_encadenada_o_importada_calla() {
        let bueno = "async function cargar(url: string) {\n  await Promise.resolve(url);\n}\nasync function iniciar() {\n  await cargar('/a');\n  void cargar('/b');\n  cargar('/c').catch(() => {});\n  cargar('/d').then(() => {});\n  const p = cargar('/e');\n  return p;\n}\n";
        assert_eq!(cuenta(bueno), 0);
        assert_eq!(cuenta("import { cargar } from './api';\ncargar('/a');\n"), 0);
        let expresion = "async function cargar(u: string) {}\nconst lista = [\n  cargar('a'),\n];\nconsole.log(cargar('b'));\ncargar('c') && true;\n";
        assert_eq!(cuenta(expresion), 0);
    }
}
