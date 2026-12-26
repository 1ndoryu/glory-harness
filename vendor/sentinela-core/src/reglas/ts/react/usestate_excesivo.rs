/*! `usestate-excesivo`: un componente con ocho estados sueltos.

[por que 8] Siete se sigue leyendo; a partir de ocho, los cambios llegan descoordinados porque
nadie ve el conjunto. Lo que suele ocurrir aquí es que el componente necesita un `useReducer` o
un store. Al ser un defecto de componente, se informa una vez por archivo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

const TOPE: usize = 7;

static USESTATE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\buseState\s*[<(]")
});

pub struct UseStateExcesivo;

impl Regla for UseStateExcesivo {
    fn nombre(&self) -> &'static str { "usestate-excesivo" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Más de 7 `useState` en un archivo" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(usestate) = USESTATE.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let usos: Vec<usize> = apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l) && usestate.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| i + 1)
            .collect();
        if usos.len() <= TOPE { return Vec::new(); }
        let linea = usos.get(TOPE).copied().unwrap_or(1);
        vec![Hallazgo::nuevo(self.nombre(), ruta, linea,
            format!("{} `useState` en el archivo; agrupa en `useReducer` o en un store", usos.len()))]
    }
}
