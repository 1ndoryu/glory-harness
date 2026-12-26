/*! `useeffect-sin-cleanup`: un efecto que se suscribe y no se desuscribe.

[por que] Un `useEffect` que registra algo (intervalo, observador, listener, suscripción) y no
devuelve una función de limpieza deja el registro vivo tras desmontar: el doble montaje de
React 18 lo duplica y el estado se escribe sobre un componente muerto.

Solo cuenta el efecto que **registra** algo; uno que solo calcula un valor no necesita limpieza, y
los que ya devuelven `return () =>` o usan un `AbortController` quedan fuera. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static EFECTO: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\buseEffect\s*\("));

/// Registros que sobreviven al desmontaje si nadie los retira.
static REGISTRA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(setInterval|setTimeout|addEventListener|subscribe|onSnapshot|observe|connect)\s*\(")
});
static LIMPIA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    // `useEffect(() => parar, [])` devuelve la función de limpieza sin escribir `return () =>`:
    // la flecha devuelve el identificador y React lo llama al desmontar.
    apoyo::compilar(r"(?i)(return\s*\(\s*\)\s*=>|clearInterval|clearTimeout|removeEventListener|unsubscribe|\.disconnect\s*\(|abort\s*\(|AbortController|=>\s*[A-Za-z_$][\w$]*\s*,\s*\[)")
});

pub struct UseEffectSinCleanup;

impl Regla for UseEffectSinCleanup {
    fn nombre(&self) -> &'static str { "useeffect-sin-cleanup" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "`useEffect` que se suscribe sin limpiar" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(efecto), Some(registra), Some(limpia)) =
            (EFECTO.as_ref(), REGISTRA.as_ref(), LIMPIA.as_ref())
        else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) || !efecto.is_match(linea) { continue; }
            let hasta = apoyo::fin_de_bloque(&lineas, i).unwrap_or(i);
            let cuerpo = (i, hasta);
            if !apoyo::alguna(&lineas, cuerpo.0, cuerpo.1, registra) { continue; }
            if apoyo::alguna(&lineas, cuerpo.0, cuerpo.1, limpia) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "el efecto se suscribe y no limpia; devuelve una función de limpieza"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        UseEffectSinCleanup.analizar("a.tsx", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// La flecha que devuelve la función de limpieza ya limpia; la que solo registra, no.
    #[test]
    fn la_flecha_que_devuelve_la_limpieza_calla() {
        assert_eq!(cuenta("useEffect(() => parar, []);\n"), 0);
        // La flecha devuelve la limpieza y el registro está en la misma línea del efecto.
        assert_eq!(cuenta("useEffect(() => parar, []); const id = setInterval(tic, 1000);\n"), 0);
        let efecto = "useEffect(() => {\n  const id = setInterval(tic, 1000);\n}, []);\n";
        assert_eq!(cuenta(efecto), 1);
    }
}
