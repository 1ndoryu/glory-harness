/*! `path-join-sin-canonicalize`: una ruta de disco armada con un segmento que viene de fuera.

[por que] `dir.join(entrada)` con `entrada = "../../etc/passwd"` escapa del directorio base: es la
travesía de ruta clásica. Si el segmento es un literal o una constante, es estático y no cuenta;
si sale de la petición, hay que `canonicalize()` y comprobar que sigue dentro de la base. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `.join(` cuyo argumento no es un literal.
static JOIN: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"\.join\s*\(\s*(&?[a-zA-Z_][a-zA-Z0-9_:.]*)"#)
});

pub struct PathJoinSinCanonicalize;

/// ¿El segmento es una constante? En Rust, un identificador solo en mayúsculas es un `const` o un
/// `static` por convención: no viene de fuera y no puede escapar del directorio.
fn es_constante(segmento: &str) -> bool {
    let ultimo = segmento.trim_start_matches('&').rsplit([':', '.']).next().unwrap_or("");
    let letras: Vec<char> = ultimo.chars().filter(|c| c.is_alphabetic()).collect();
    !letras.is_empty() && letras.iter().all(|c| c.is_uppercase())
}

impl Regla for PathJoinSinCanonicalize {
    fn nombre(&self) -> &'static str { "path-join-sin-canonicalize" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`.join()` con un segmento dinámico sin comprobar la base" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(join) = JOIN.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            let Some(c) = join.captures(linea) else { continue };
            let Some(segmento) = c.get(1).map(|m| m.as_str()) else { continue };
            if es_constante(segmento) { continue; }
            if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            // La comprobación suele ir antes del `join` (`validate_key(key)?`) o después
            // (`canonicalize()`, `starts_with(base)`): la ventana mira las tres líneas de cada lado.
            let desde = i.saturating_sub(3);
            let ventana = lineas.get(desde..(i + 4).min(lineas.len())).unwrap_or(&[]).join("\n");
            if ["canonicalize", "starts_with(", "Component::Normal", "validate_", "validar_", "sanitiza"]
                .iter().any(|m| ventana.contains(m))
            {
                continue;
            }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                format!("`.join({segmento})` con ruta dinámica; canonicaliza y comprueba la base")));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        PathJoinSinCanonicalize.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// Un segmento ya validado antes del `join` no necesita canonicalizar otra vez.
    #[test]
    fn el_segmento_validado_antes_calla_y_el_crudo_dispara() {
        let validado = "fn resolve(&self, key: &str) -> PathBuf {\n    validate_key(key)?;\n    self.root.join(key)\n}\n";
        assert_eq!(cuenta(validado), 0);
        let crudo = "fn resolve(&self, key: &str) -> PathBuf {\n    self.root.join(key)\n}\n";
        assert_eq!(cuenta(crudo), 1);
    }
}
