/*! Lenguaje de un archivo, deducido solo por su extensión.

[por que] El motor pre-procesa distinto según el lenguaje (comentarios de CSS, cadenas de Rust) y
los recuentos de `escaneados:` se publican por lenguaje. Una tabla permite añadir lenguajes sin
tocar el escáner. */

use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lenguaje {
    Rust,
    Ts,
    Js,
    Css,
    /// Scripts de shell: el caso real de `git-add-all` y de cualquier orden pegada al repo.
    Sh,
    /// [SG-213] Python: comentarios `#`, cadenas triples y bloques por indentación.
    Py,
    Html,
    Toml,
    Otro,
}

impl Lenguaje {
    pub fn de(ruta: &Path) -> Self {
        let ext = ruta.extension().and_then(|e| e.to_str()).unwrap_or("");
        match ext {
            "rs" => Self::Rust,
            "ts" | "tsx" | "mts" | "cts" => Self::Ts,
            "js" | "jsx" | "mjs" | "cjs" => Self::Js,
            "css" => Self::Css,
            "sh" | "bash" => Self::Sh,
            "py" => Self::Py,
            "html" | "htm" => Self::Html,
            "toml" => Self::Toml,
            _ => Self::Otro,
        }
    }

    /// Solo se analizan lenguajes con motor léxico; el resto se ignora sin ruido.
    pub fn es_fuente(self) -> bool {
        !matches!(self, Self::Otro | Self::Toml | Self::Html)
    }

    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Rust => "rs",
            Self::Ts => "ts",
            Self::Js => "js",
            Self::Css => "css",
            Self::Sh => "sh",
            Self::Py => "py",
            Self::Html => "html",
            Self::Toml => "toml",
            Self::Otro => "otro",
        }
    }

    /// ¿Los comentarios de línea (`//`) existen en este lenguaje? CSS solo tiene bloque;
    /// shell y Python usan `#`, que no es `//`.
    pub fn tiene_comentario_linea(self) -> bool {
        !matches!(self, Self::Css | Self::Sh | Self::Py)
    }

    /// Comentario de línea propio del lenguaje, si lo tiene (`#` en shell y Python).
    pub fn comentario_linea(self) -> Option<u8> {
        match self {
            Self::Sh | Self::Py => Some(b'#'),
            _ if self.tiene_comentario_linea() => Some(b'/'),
            _ => None,
        }
    }
}
