/*! `cors-abierto-rs`: CORS abierto a cualquier origen en producción.

[por que] `CorsLayer::permissive()` o `allow_origin(Any)` convierte la API en pública de
navegador: cualquier web puede llamarla con las credenciales de la víctima cuando hay cookies.
Los orígenes se configuran por entorno y, si la lista está vacía, se falla cerrado. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static ABIERTO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"CorsLayer::permissive\s*\(|allow_origin\s*\([^)]*Any|AllowOrigin::any\s*\(")
});

pub struct CorsAbierto;

impl Regla for CorsAbierto {
    fn nombre(&self) -> &'static str { "cors-abierto-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "CORS abierto a cualquier origen (permissive/Any)" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(abierto) = ABIERTO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let mut desde = 0usize;
        for (i, linea) in vista.con_cadenas.split('\n').enumerate() {
            let ln = i + 1;
            let ini = desde;
            desde += linea.len() + 1;
            // Guarda de desarrollo: el abierto solo tras cfg!(debug_assertions) (en la linea o la anterior).
            let anterior = if i > 0 { vista.texto_linea(i) } else { "" };
            if e.en_test(ln) || !abierto.is_match(linea) { continue; }
            if linea.contains("debug_assertions") || anterior.contains("debug_assertions") { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let pos = abierto.find(linea).map_or(0, |m| m.start());
            if apoyo::zona(vista, ini + pos) == apoyo::Zona::Comentario { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "CORS abierto a cualquier origen; configura los orígenes del entorno y falla cerrado si la lista está vacía"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        CorsAbierto.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// Permissive/Any disparan; la guarda de debug y los orígenes explícitos no.
    #[test]
    fn sg124_cors_abierto_dispara_y_la_guarda_no() {
        assert_eq!(cuenta("let l = CorsLayer::permissive();\n"), 1);
        assert_eq!(cuenta("let l = CorsLayer::new().allow_origin(Any);\n"), 1);
        assert_eq!(cuenta("let l = CorsLayer::new().allow_origin(AllowOrigin::any());\n"), 1);
        assert_eq!(cuenta("if cfg!(debug_assertions) { CorsLayer::permissive() }\n"), 0);
        assert_eq!(cuenta("let l = CorsLayer::new().allow_origin([\"https://app.ejemplo\"]);\n"), 0);
    }
}
