/*! `secreto-hardcodeado`: una credencial escrita en el código.

[por que exige literal largo] Marcar `password = ""` o `secret = process.env.X` llenaría el
reporte de falsos positivos y el agente aprendería a ignorarlo. Se piden 8 caracteres y que el
valor no sea una variable, una llamada ni un placeholder obvio.

[por que también interpola en la URL] `postgres://user:clave@host` es la forma más común de
filtrar una credencial a un repositorio. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `clave/password/token/api_key = "…"` con 8+ caracteres que no parezcan un marcador.
static ASIGNACION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(
        r#"(?i)\b(api[_-]?key|secret|password|passwd|token|private[_-]?key|access[_-]?key)\b\s*[:=]\s*["']([^"'\s]{8,})["']"#,
    )
});
/// Credencial embebida en una URL.
static URL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b[a-z][a-z0-9+.-]*://[^/\s:@]+:[^/\s@]{4,}@")
});

pub struct SecretoHardcodeado;

impl Regla for SecretoHardcodeado {
    fn nombre(&self) -> &'static str { "secreto-hardcodeado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Credencial escrita como literal en el código" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        for (i, linea) in vista.con_cadenas.split('\n').enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let por_asignacion = ASIGNACION.as_ref().is_some_and(|p| {
                p.captures(linea).is_some_and(|c| c.get(2).is_some_and(|v| !es_marcador(v.as_str())))
            });
            let por_url = URL.as_ref().is_some_and(|p| p.is_match(linea));
            if por_asignacion || por_url {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "credencial en el código; muévela a `.env` y léela del entorno"));
            }
        }
        salida
    }
}

/// Valores que en realidad son marcadores: el reporte no debe crecer con ellos.
fn es_marcador(valor: &str) -> bool {
    let v = valor.to_ascii_lowercase();
    v.contains("xxx") || v.contains("cambio") || v.contains("example") || v.contains("placeholder")
        || v.contains("${") || v.contains("{{") || v.starts_with("your") || v == "changeme"
}
