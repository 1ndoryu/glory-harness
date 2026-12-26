/*! `cliente-http-por-llamada-rs`: un cliente HTTP nuevo (sin timeout) en cada llamada.

[por que] `Client::new()` por petición paga el pool de conexiones cada vez y, peor,
no lleva timeout: un servidor colgado cuelga el handler. `reqwest::get` es el mismo
atajo. El constructor bueno se escribe una vez (`OnceLock`/estado) con `.timeout(...)`
y se reutiliza; `DefaultBodyLimit::disable()` en Axum quita el tope de cuerpo entrante.
SG-126. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static CREA_CLIENTE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\bClient::(new|builder)\s*\(|\breqwest::get\s*\(|DefaultBodyLimit::disable\s*\(")
});
static TIMEOUT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(connect_)?timeout\s*\(")
});

pub struct ClienteHttpPorLlamada;

/// ¿La linea vive en la inicializacion compartida (OnceLock/LazyLock/get_or_init cerca)?
fn en_inicializacion_compartida(lineas: &[&str], i: usize) -> bool {
    let marcas = ["OnceLock", "LazyLock", "get_or_init"];
    (0..=2).any(|k| i >= k && marcas.iter().any(|m| lineas[i - k].contains(m)))
        || (1..=2).any(|k| lineas.get(i + k).is_some_and(|l| marcas.iter().any(|m| l.contains(m))))
}

impl Regla for ClienteHttpPorLlamada {
    fn nombre(&self) -> &'static str { "cliente-http-por-llamada-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "Cliente HTTP por llamada o sin timeout (reqwest)" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(crea), Some(timeout)) = (CREA_CLIENTE.as_ref(), TIMEOUT.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(l) || !crea.is_match(l) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let es_builder = l.contains("Client::builder");
            if es_builder {
                // El timeout puede ir en las lineas siguientes de la misma cadena.
                let ventana: String = lineas[i..=(i + 6).min(lineas.len().saturating_sub(1))].join(" ");
                if timeout.is_match(&ventana) { continue; }
            } else if en_inicializacion_compartida(&lineas, i) {
                continue; // el cliente compartido de OnceLock/estado se construye una vez
            }
            let mensaje = if l.contains("DefaultBodyLimit::disable") {
                "DefaultBodyLimit::disable() quita el tope de cuerpo: acota el tamaño entrante"
            } else if es_builder {
                "builder de cliente HTTP sin timeout a la vista: añade `.timeout(...)` y reutiliza el cliente"
            } else if l.contains("reqwest::get") {
                "reqwest::get crea un cliente sin timeout por llamada: comparte un Client con `.timeout(...)`"
            } else {
                "cliente HTTP nuevo por llamada (sin timeout ni pool): constrúyelo una vez (OnceLock/estado) con `.timeout(...)`"
            };
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln, mensaje));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        ClienteHttpPorLlamada.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-126: new/get/builder-sin-timeout y body limit disparan; OnceLock y builder con timeout no.
    #[test]
    fn sg126_cliente_por_llamada_dispara() {
        assert_eq!(cuenta("fn a() { let c = reqwest::Client::new(); }\n"), 1);
        assert_eq!(cuenta("fn a() { let r = reqwest::get(url).await; }\n"), 1);
        assert_eq!(cuenta("fn a() { let c = Client::builder().build(); }\n"), 1);
        assert_eq!(cuenta("fn a() { axum::extract::DefaultBodyLimit::disable() }\n"), 1);
        assert_eq!(cuenta("fn a() { let c = Client::builder()\n    .timeout(Duration::from_secs(5))\n    .build(); }\n"), 0);
        assert_eq!(cuenta("static C: OnceLock<Client> = OnceLock::new();\nfn a() -> Client { C.get_or_init(Client::new).clone() }\n"), 0);
    }
}
