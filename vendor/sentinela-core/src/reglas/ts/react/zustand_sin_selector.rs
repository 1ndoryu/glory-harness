/*! `zustand-sin-selector`: leer el store entero hace que cada cambio repinte.

[por que] `useStore()` sin selector suscribe al componente a todo el store: cualquier cambio de
cualquier campo lo vuelve a pintar, aunque no use ese campo. `zustand-sin-selector` marca la
llamada sin argumento; `zustand-objeto-selector` marca el selector que devuelve un objeto literal
(`s => ({a: s.a, b: s.b})`), que crea una referencia nueva en cada pasada y provoca el mismo
repintado infinito que el selector no tenía. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Llamada a un hook de store sin argumentos: `useStore()`.
static SIN_ARGUMENTO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\buse[A-Z][\w$]*Store\s*\(\s*\)")
});
/// Selector que construye un objeto literal: `s => ({ … })` o `s => { return { … } }`.
static OBJETO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"=>\s*\(\s*\{")
});

fn reporta(ruta: &str, regla: &'static str, linea: usize, mensaje: &str) -> Hallazgo {
    Hallazgo::nuevo(regla, ruta, linea, mensaje)
}

pub struct ZustandSinSelector;
pub struct ZustandObjetoSelector;

impl Regla for ZustandSinSelector {
    fn nombre(&self) -> &'static str { "zustand-sin-selector" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Hook de store sin selector" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(sin) = SIN_ARGUMENTO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l) && sin.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| reporta(ruta, self.nombre(), i + 1,
                "store sin selector: el componente se repinta con cualquier cambio"))
            .collect()
    }
}

impl Regla for ZustandObjetoSelector {
    fn nombre(&self) -> &'static str { "zustand-objeto-selector" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Selector de store que devuelve un objeto literal" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(objeto) = OBJETO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                // Solo cuenta si la línea pasa el selector a un hook de store.
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l)
                    && l.contains("Store(") && objeto.is_match(l)
                    && !l.contains("useShallow")
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| reporta(ruta, self.nombre(), i + 1,
                "selector que devuelve un objeto nuevo: usa selectores atómicos o `useShallow`"))
            .collect()
    }
}
