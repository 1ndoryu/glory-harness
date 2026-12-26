/*! `unsafe-sin-justificacion`: un bloque `unsafe` sin decir por qué es correcto.

[por que] `unsafe` es una promesa al compilador; sin el comentario que la enumera, el siguiente
que lo lea no puede comprobar si sigue siendo válida. Se exige `// SAFETY:` (la convención de
Rust) o `// sentinela-ok(unsafe-sin-justificacion): motivo` en la línea o la anterior. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

// SG-123: tambien `unsafe trait`, `unsafe extern` y el atributo `#[unsafe(...)]`.
static UNSAFE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\bunsafe\s*(\{|fn\b|impl\b|trait\b|extern\b)|#\[\s*unsafe\s*\(")
});

pub struct UnsafeSinJustificacion;

impl Regla for UnsafeSinJustificacion {
    fn nombre(&self) -> &'static str { "unsafe-sin-justificacion" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`unsafe` sin comentario `// SAFETY:` que lo justifique" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(unsafe_) = UNSAFE.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.original.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || !unsafe_.is_match(linea) || apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                continue;
            }
            let contexto = lineas.get(i.saturating_sub(2)..=i).unwrap_or(&[]).join("\n");
            if !contexto.contains("SAFETY:") {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "`unsafe` sin `// SAFETY:` que explique por qué es correcto"));
            }
        }
        salida
    }
}


#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        UnsafeSinJustificacion.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-123: trait/extern/atributo unsafe exigen SAFETY igual que el bloque.
    #[test]
    fn sg123_unsafe_trait_extern_y_atributo_exigen_safety() {
        assert_eq!(cuenta("unsafe trait Compartido {}\n"), 1);
        assert_eq!(cuenta("unsafe extern \"C\" { fn a(); }\n"), 1);
        assert_eq!(cuenta("#[unsafe(no_mangle)]\npub static X: u8 = 0;\n"), 1);
        assert_eq!(cuenta("// SAFETY: el llamante garantiza la alineacion de X.\nunsafe trait Compartido {}\n"), 0);
        assert_eq!(cuenta("unsafe { peligro(); }\n"), 1);
    }
}