/*! `secreto-en-log`: un token impreso en la salida de un servicio.

[por que no basta buscar «token»] Los contadores se llaman `tokens_before`; lo que filtra es la
credencial en la línea de log. Se exige una macro de log y una palabra secreta en la línea. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static LOG: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(println|print|eprintln|eprint|trace|debug|info|warn|error|log)!\s*\(")
});
static SECRETO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(password|passwd|secret|token|api[_-]?key|authorization|bearer|credencial)\b")
});

pub struct SecretoEnLog;

/// ¿La palabra secreta de la línea acaba impresa como valor?
///
/// Un `.len()`, un `.is_empty()` o un `==` la consultan sin exponerla: el hallazgo solo procede
/// cuando la palabra aparece dentro de la cadena de formato (`{}`, `{x}`), como `$var`, o como
/// argumento directo de la macro.
fn expone_el_valor(vista: &Vista, linea: &str, ini: usize, secreto: &Regex) -> bool {
    secreto.find_iter(linea).any(|m| {
        let pos = ini + m.start();
        if apoyo::zona(vista, pos) == apoyo::Zona::Cadena { return true; }
        let cola = linea.get(m.end()..).unwrap_or("").trim_start();
        let solo_consulta = [".len(", ".is_empty(", ".chars(", ".as_bytes(", ".trim(", " ==", " != ", "== ", "!="]
            .iter()
            .any(|c| cola.starts_with(c));
        !solo_consulta
    })
}

impl Regla for SecretoEnLog {
    fn nombre(&self) -> &'static str { "secreto-en-log" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Credencial interpolada en una línea de log" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(log), Some(secreto)) = (LOG.as_ref(), SECRETO.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let mut desde = 0usize;
        for (i, linea) in vista.con_cadenas.split('\n').enumerate() {
            let ln = i + 1;
            let ini = desde;
            desde += linea.len() + 1;
            if e.en_test(ln) || !log.is_match(linea) || !secreto.is_match(linea) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            // [por que se mira el nombre y no la palabra] `password.len()` cuenta sin imprimir el
            // valor; lo que filtra es el secreto en sí. Solo cuenta si la variable/palabra viaja
            // como dato: dentro de una cadena de formato, interpolada, o como argumento suelto.
            if !expone_el_valor(vista, linea, ini, secreto) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "posible credencial en el log; enmascara o cuenta sin el valor"));
        }
        salida
    }
}
