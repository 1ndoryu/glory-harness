/*! `fetch-sin-timeout`: una petición que puede quedarse colgada para siempre.

[por que importa] Sin `signal`, un servidor que no contesta deja la promesa viva y con ella el
`await` del handler: el proceso acumula peticiones hasta agotarse. Se exige `AbortSignal.timeout`,
un `AbortController` en el archivo, o un cliente con timeout propio (`axios` con `timeout:`).

La comprobación es por llamada: se mira la llamada entera (puede ocupar varias líneas) y se acepta
cualquier `signal` en ella. `fetch` de un cliente ya envuelto (`api.get`, `cliente.fetch`) no entra
si el envoltorio no se llama `fetch`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `fetch(` sin receptor de objeto: el global del navegador y de Node 18+.
static LLAMADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(^|[^.\w])fetch\s*\(")
});
/// Cualquier forma de acotar la espera dentro de la llamada.
static ACOTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    // `signal,` (propiedad abreviada: `fetch(url, { headers, signal })`) también acota la espera.
    apoyo::compilar(r"(?i)(signal\s*[:,}]|AbortSignal\.timeout|AbortController|timeout\s*:)")
});

pub struct FetchSinTimeout;

impl Regla for FetchSinTimeout {
    fn nombre(&self) -> &'static str { "fetch-sin-timeout" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "`fetch` sin `signal` ni `AbortController`" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(llamada), Some(acota)) = (LLAMADA.as_ref(), ACOTA.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) || !llamada.is_match(linea) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            // La llamada puede continuar en las líneas siguientes hasta cerrar su paréntesis.
            let hasta = apoyo::fin_de_llamada(&lineas, i).unwrap_or(i);
            let cubierto = apoyo::alguna(&lineas, i, hasta, acota);
            if !cubierto {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "`fetch` sin timeout: añade `signal: AbortSignal.timeout(ms)`"));
            }
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuenta(texto: &str) -> usize {
        FetchSinTimeout.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// La propiedad abreviada `signal` (sin `:`) también acota la espera.
    #[test]
    fn el_signal_abreviado_calla() {
        assert_eq!(cuenta("const r = await fetch(url, { headers, signal });\n"), 0);
        assert_eq!(cuenta("await fetch(url, { signal: AbortSignal.timeout(5000) });\n"), 0);
        // Sin nada que acote la espera, sí avisa.
        assert_eq!(cuenta("await fetch(url, { headers });\n"), 1);
    }
}
