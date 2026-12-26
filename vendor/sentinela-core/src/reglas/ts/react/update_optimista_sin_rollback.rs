/*! `update-optimista-sin-rollback`: pintar el resultado antes de que el servidor conteste.

[por que] Un update optimista sin vuelta atrás deja la pantalla mintiendo cuando la petición
falla: el usuario ve guardado lo que no se guardó. Se reconoce la escritura local seguida de una
llamada asíncrona, y se exige un `catch`/`finally`/rollback en el mismo tramo.

Solo cuenta cuando la escritura, la petición y la compensación están en la **misma función**: en
capas distintas no se puede saber aquí si hay compensación, y acusar sería adivinar. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Escritura local inmediata: `setX(...)` / `set({...})` del store.
static ESCRIBE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(set[A-Z][\w$]*|set)\s*\(")
});
/// Petición que puede fallar después.
static PIDE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(\bawait\s+fetch\s*\(|api\.(post|put|patch|delete)|mutate\s*\(|\.send\s*\()")
});
static COMPENSA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(\bcatch\b|\bfinally\b|rollback|revert|restaurar|revertir|deshacer|anterior)")
});

/// Índice de la línea que abre la función que contiene `linea`.
///
/// [por que exige más aperturas que cierres] La propia línea de la petición puede traer un objeto
/// literal (`fetch(url, { method: "POST" })`) y abrir y cerrar llaves en el mismo renglón; eso no
/// la convierte en el inicio de la función.
fn inicio_de_funcion(lineas: &[&str], linea: usize) -> usize {
    for i in (0..=linea).rev() {
        let t = lineas.get(i).copied().unwrap_or("").trim();
        let abre = t.bytes().filter(|b| *b == b'{').count();
        let cierra = t.bytes().filter(|b| *b == b'}').count();
        if abre > cierra && (t.contains("=> {") || t.starts_with("function") || t.contains('(')) {
            return i;
        }
    }
    0
}

pub struct UpdateOptimistaSinRollback;

impl Regla for UpdateOptimistaSinRollback {
    fn nombre(&self) -> &'static str { "update-optimista-sin-rollback" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Escritura optimista sin compensación al fallar" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(escribe), Some(pide), Some(compensa)) = (ESCRIBE.as_ref(), PIDE.as_ref(), COMPENSA.as_ref())
        else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) || !pide.is_match(linea) { continue; }
            // La función que contiene la petición: escritura y compensación se buscan dentro.
            let ini = inicio_de_funcion(&lineas, i);
            let fin = apoyo::fin_de_bloque(&lineas, ini).unwrap_or(i);
            // La escritura tiene que ser de este tramo: en JSX una línea puede traer los `setX`
            // de tres pasos distintos y no son la escritura que precede a esta petición.
            let desde = ini.max(i.saturating_sub(3));
            if !apoyo::alguna(&lineas, desde, i, escribe) { continue; }
            if apoyo::alguna(&lineas, ini, fin, compensa) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "escritura optimista sin vuelta atrás; guarda el valor previo y restáuralo al fallar"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        UpdateOptimistaSinRollback.analizar("a.tsx", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Un `mutate()` de JSX sin escritura local no es un update optimista.
    #[test]
    fn el_mutate_sin_escritura_previa_calla() {
        let jsx = "{paso === 2 && <Button onClick={() => mutation.mutate()}>Guardar</Button>}\n";
        assert_eq!(cuenta(jsx), 0);
        let optimista = "function guardar() {\n  setLista(nueva);\n  return api.put(url, nueva);\n}\n";
        assert_eq!(cuenta(optimista), 1);
        // Un `setX` cinco líneas más arriba, en el mismo JSX, no es la escritura de esta petición.
        let lejos = "function guardar() {\n  setLista(nueva);\n  a();\n  b();\n  c();\n  return api.put(url, nueva);\n}\n";
        assert_eq!(cuenta(lejos), 0);
    }
}
