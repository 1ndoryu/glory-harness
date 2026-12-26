/*! `resultado-ignorado-rs`: `let _ =` sobre I/O, proceso, BD o red sin decir por qué.

[por que] Tirar el `Result` de escribir un archivo, lanzar un proceso o borrar una
carpeta convierte el fallo en silencio: nadie sabrá que el dato no llegó. Hay limpiezas
best-effort legítimas; por eso el arreglo no es manejar siempre, sino escribir el motivo
(comentario de 15+ caracteres en la línea o la anterior, o `sentinela-ok` auditado).
Acotado a I/O/proceso/BD/red: un `tx.send` ignorado no es de esta regla. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static LET_TERRITORIO: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\blet\s+_\s*="));

const CLAVES: &[&str] = &[
    "std::fs::", "fs::", "Command", "sqlx", "reqwest", "remove_", "create_",
    "rename(", "write_all", "writeln!", ".kill(", ".wait(",
];

pub struct ResultadoIgnorado;

impl Regla for ResultadoIgnorado {
    fn nombre(&self) -> &'static str { "resultado-ignorado-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`let _ =` sobre I/O/proceso/BD/red sin motivo escrito" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let letra = LET_TERRITORIO.as_ref();
        let Some(letra) = letra else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || !letra.is_match(linea) { continue; }
            // La llamada puede abrir en la linea siguiente (`let _ =\n fs::write(..)`).
            let siguiente = lineas.get(i + 1).copied().unwrap_or("");
            let texto = format!("{linea} {siguiente}");
            if !CLAVES.iter().any(|c| texto.contains(c)) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            if motivo_en_vecinas(vista, ln) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "resultado de I/O/proceso/BD/red ignorado: manéjalo o escribe el motivo (comentario de 15+ caracteres)"));
        }
        salida
    }
}

/// Motivo en la propia linea o en la anterior: comentario `//` con 15+ caracteres utiles.
fn motivo_en_vecinas(vista: &Vista, ln: usize) -> bool {
    [ln, ln.saturating_sub(1)].iter().any(|l| {
        if *l == 0 { return false; }
        let texto = vista.texto_linea(*l);
        match texto.find("//") {
            Some(p) => texto[p + 2..].trim_start_matches('/').trim().chars().count() >= 15,
            None => false,
        }
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        ResultadoIgnorado.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-125: let _ sobre fs/proceso sin motivo dispara; con motivo o fuera de I/O, no.
    #[test]
    fn sg125_resultado_ignorado_sin_motivo_dispara() {
        assert_eq!(cuenta("fn a() { let _ = std::fs::remove_file(ruta); }\n"), 1);
        assert_eq!(cuenta("fn a() { let _ = Command::new(\"x\").status(); }\n"), 1);
        assert_eq!(cuenta("fn a() { let _ =\n std::fs::write(ruta, datos); }\n"), 1);
        assert_eq!(cuenta("fn a() { let _ = std::fs::remove_file(ruta); } // limpieza best-effort: si ya no existe no importa\n"), 0);
        assert_eq!(cuenta("fn a() {\n    // rotacion best-effort: si falla, el log ya esta lleno y se corta\n    let _ = std::fs::rename(a, b);\n}\n"), 0);
        assert_eq!(cuenta("fn a() { let _ = tx.send(msg); }\n"), 0, "un canal no es I/O de esta regla");
    }
}
