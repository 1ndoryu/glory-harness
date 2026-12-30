/*! `error-silenciado`: un `catch` vacío que se traga el fallo sin decirlo.

[por que solo vacío] Un `catch` con `console.error` sigue siendo visible; uno vacío hace que el
bug aparezca tres capas más arriba sin rastro. Se busca en `vista.codigo`, no en `con_cadenas`:
allí los comentarios ya están en blanco y un `catch` comentado no cuenta como código. Se respeta
`sentinela-ok`.

[por que una ventana de líneas] `\{[^}]*\}` sobre el archivo entero casaría a través de llaves
anidadas; se comprueba línea a línea con un estado de «catch abierto sin cuerpo». */

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct ErrorSilenciado;

impl Regla for ErrorSilenciado {
    fn nombre(&self) -> &'static str { "error-silenciado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`catch {}` vacío que oculta el error" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if vista.lenguaje == Lenguaje::Py {
            return analizar_py(ruta, vista);
        }
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        for (i, linea) in lineas.iter().enumerate() {
            let Some(p) = linea.find("catch") else { continue };
            let cola = linea.get(p..).unwrap_or("");
            let Some(abre) = cola.find('{') else { continue };
            // Lo que sigue a `{`: si se cierra aquí y no hay nada, es un catch vacío.
            let tras = cola.get(abre + 1..).unwrap_or("");
            let vacio = match tras.find('}') {
                Some(cierre) => tras.get(..cierre).is_some_and(|c| c.trim().is_empty()),
                // El `}` está en la línea siguiente: basta con que la siguiente sea `}`.
                None => lineas.get(i + 1).is_some_and(|s| s.trim().starts_with('}')),
            };
            let ln = i + 1;
            if vacio && !e.en_test(ln) && !apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln, "el `catch` no deja rastro del fallo"));
            }
        }
        salida
    }
}

/// [SG-213] Variante Python: `except` cuyo cuerpo está vacío o solo tiene `pass`/`...`.
/// El hallazgo se ancla en la línea del `pass`/`...` (lo que el agente acaba de escribir); en un
/// `except: pass` de una línea o un cuerpo vacío, en la del propio `except`.
fn analizar_py(ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
    let e = vista.estructura(ruta);
    let lineas: Vec<&str> = vista.codigo.split('\n').collect();
    let mut salida = Vec::new();
    for (i, linea) in lineas.iter().enumerate() {
        let Some(cabeza) = apoyo::except_py(linea) else { continue };
        let ln_except = i + 1;
        if e.en_test(ln_except) { continue; }
        let cuerpo = apoyo::cuerpo_py(&lineas, i, cabeza.indent);
        let vacio = if cuerpo.is_empty() {
            let resto = cabeza.resto.trim();
            resto.is_empty() || resto == "pass" || resto == "..."
        } else {
            cuerpo.iter().all(|(_, l)| matches!(l.trim(), "pass" | "..."))
        };
        if !vacio { continue; }
        // [V69] `try/except/else` de aserción: el `except` vacío es el caso esperado y el
        // `else` relanza si la excepción no ocurrió. No silencia nada: comprueba que falla.
        if else_relanza(&lineas, i, cabeza.indent) { continue; }
        let ln = cuerpo.first().map_or(ln_except, |(n, _)| *n);
        if e.en_test(ln) || apoyo::suprimida(ruta, vista, "error-silenciado", ln) { continue; }
        salida.push(Hallazgo::nuevo("error-silenciado", ruta, ln, "el `except` no deja rastro del fallo"));
    }
    salida
}

/// [V69] ¿El `try` de este `except` tiene un `else` que relanza? Es el idioma de aserción
/// (`try: f()\nexcept Error: pass\nelse: raise AssertionError(...)`): el `pass` no esconde el
/// fallo, lo convierte en prueba.
fn else_relanza(lineas: &[&str], i_except: usize, indent: usize) -> bool {
    let mut j = i_except + 1;
    while let Some(texto) = lineas.get(j) {
        let t = texto.trim();
        if t.is_empty() { j += 1; continue; }
        let ind = crate::estructura::indentacion(texto);
        if ind > indent { j += 1; continue; }
        if ind < indent { return false; }
        let Some(resto) = t.strip_prefix("else") else { return false };
        if !resto.trim_start().starts_with(':') { return false; }
        return apoyo::cuerpo_py(lineas, j, ind)
            .iter()
            .any(|(_, l)| l.trim_start().starts_with("raise"));
    }
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuenta_py(texto: &str) -> usize {
        ErrorSilenciado.analizar("tarea.py", &Vista::nueva(Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_el_except_vacio_o_con_pass_dispara() {
        assert_eq!(cuenta_py("try:\n    leer()\nexcept Exception:\n    pass\n"), 1);
        assert_eq!(cuenta_py("try:\n    leer()\nexcept Exception:\n    ...\n"), 1);
        assert_eq!(cuenta_py("try:\n    leer()\nexcept Exception: pass\n"), 1);
    }

    /// [V69] El `pass` de un `try/except/else` que relanza en el `else` es una aserción, no un
    /// error tragado: el patrón apareció en los scripts de verificación del agente (A/B V66).
    #[test]
    fn py_el_except_pass_de_una_aserccion_con_else_raise_calla() {
        let asercion = "try:\n    crear(0)\nexcept ErrorCache:\n    pass\nelse:\n    raise AssertionError('aceptado')\n";
        assert_eq!(cuenta_py(asercion), 0);
        let sin_raise = "try:\n    crear(0)\nexcept ErrorCache:\n    pass\nelse:\n    print('ok')\n";
        assert_eq!(cuenta_py(sin_raise), 1);
    }

    #[test]
    fn py_el_except_con_cuerpo_o_que_relanza_calla() {
        let devuelve = "try:\n    leer()\nexcept Exception as e:\n    return False\n";
        assert_eq!(cuenta_py(devuelve), 0);
        let relanza = "try:\n    leer()\nexcept KeyError:\n    raise\n";
        assert_eq!(cuenta_py(relanza), 0);
        let try_finally = "try:\n    leer()\nexcept OSError:\n    limpiar()\nfinally:\n    cerrar()\n";
        assert_eq!(cuenta_py(try_finally), 0, "finally no es un except");
    }
}
