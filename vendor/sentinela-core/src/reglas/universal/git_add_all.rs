/*! `git-add-all`: `git add .` / `git add -A` se lleva lo que no era tuyo.

[por que en cadenas] El comando vive dentro de un script o de un comentario, que son justo las
zonas que `codigo` enmascara; se busca en `con_cadenas`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static PATRON: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"git\s+add\s+(\.(\s|["']|$)|--all(\s|["']|$)|-A(\s|["']|$))"#)
});

/// ¿El `git add` es una orden y no la prosa que la describe?
///
/// `descripcion: 'Detecta git add . o git add -A.'` nombra la orden sin ejecutarla. La orden
/// empieza la línea o va justo después de una comilla o de un separador de shell.
fn es_orden(linea: &str) -> bool {
    let Some(pos) = linea.find("git add") else { return false };
    let antes = linea.get(..pos).unwrap_or("");
    if antes.trim().is_empty() { return true; }
    antes.trim_end().chars().last().is_some_and(|c| matches!(c, '"' | '\'' | '`' | ';' | '&' | '|' | '('))
}

pub struct GitAddAll;

impl Regla for GitAddAll {
    fn nombre(&self) -> &'static str { "git-add-all" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`git add .` o `-A` que arrastra cambios ajenos" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(patron) = PATRON.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        vista.con_cadenas.split('\n').enumerate()
            .filter(|(i, l)| patron.is_match(l) && es_orden(l) && !e.en_test(i + 1)
                && !apoyo::suprimida(ruta, vista, self.nombre(), i + 1))
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1, "añade archivos por nombre, nunca con `.` ni `-A`"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        GitAddAll.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// La orden dispara; la descripción que la nombra no.
    #[test]
    fn la_orden_dispara_y_la_prosa_que_la_nombra_calla() {
        assert_eq!(cuenta("git add .\n"), 1);
        assert_eq!(cuenta("run('git add -A')\n"), 1);
        assert_eq!(cuenta("  descripcion: 'Detecta git add . o git add -A.',\n"), 0);
    }
}
