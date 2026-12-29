//! Paleta y comandos de la TUI tomados del tema oscuro `opencode`
//! (`data/referencias-cli/opencode`, `packages/tui/src/theme/assets/opencode.json`).
//! Colores RGB fijos para que la TUI se vea igual en terminales con 256 colores
//! o truecolor y no dependa del esquema del sistema.

use super::*;

pub(crate) const PRIMARIO: Color = Color::Rgb(0xfa, 0xb2, 0x83);
pub(crate) const ERROR: Color = Color::Rgb(0xe0, 0x6c, 0x75);
pub(crate) const AVISO: Color = Color::Rgb(0xf5, 0xa7, 0x42);
pub(crate) const EXITO: Color = Color::Rgb(0x7f, 0xd8, 0x8f);
pub(crate) const INFO: Color = Color::Rgb(0x56, 0xb6, 0xc2);
pub(crate) const TEXTO: Color = Color::Rgb(0xee, 0xee, 0xee);
pub(crate) const TENUE: Color = Color::Rgb(0x80, 0x80, 0x80);
pub(crate) const FONDO: Color = Color::Rgb(0x0a, 0x0a, 0x0a);
pub(crate) const PANEL: Color = Color::Rgb(0x14, 0x14, 0x14);
pub(crate) const BORDE: Color = Color::Rgb(0x48, 0x48, 0x48);
pub(crate) const BORDE_ACTIVO: Color = Color::Rgb(0x60, 0x60, 0x60);
pub(crate) const DIFF_AGREGADO: Color = Color::Rgb(0x4f, 0xd6, 0xbe);
pub(crate) const DIFF_ELIMINADO: Color = Color::Rgb(0xc5, 0x3b, 0x53);
pub(crate) const DIFF_CONTEXTO: Color = Color::Rgb(0x82, 0x8b, 0xb8);
pub(crate) const DIFF_FONDO_AGREGADO: Color = Color::Rgb(0x20, 0x30, 0x3b);
pub(crate) const DIFF_FONDO_ELIMINADO: Color = Color::Rgb(0x37, 0x22, 0x2c);

/// Entrada de la paleta de comandos (`Ctrl+P`).
pub(crate) struct ComandoPaleta {
    pub etiqueta: &'static str,
    pub comando: &'static str,
    pub descripcion: &'static str,
}

/// Ayuda de `/ayuda` en la TUI: se pinta como bloque en la conversación
/// (varias líneas, desplazable) en vez de una sola línea truncada en la
/// barra de estado.
pub(crate) const AYUDA_TUI: &str = "\
comandos:
  /salir   termina la sesión (también Esc sin turno o Ctrl+C)
  /nuevo   reinicia la conversación (historial limpio)
  /export [archivo]  vuelca la conversación a Markdown
  /ayuda   muestra esta ayuda
atajos:
  Enter envía · Shift+Enter o Ctrl+J: nueva línea
  ↑↓ historial o moverse entre líneas · Ctrl+P paleta de comandos
  PgUp/PgDn, Ctrl+Alt+U/D o rueda: scroll · Ctrl+Alt+Y/E: 1 línea
  Ctrl+G inicio · Ctrl+Alt+G final · Esc interrumpe el turno (o sale) · Ctrl+C sale";

/// Comandos slash que entiende el worker de la TUI (`bucle.rs`).
pub(crate) const COMANDOS_PALETA: &[ComandoPaleta] = &[
    ComandoPaleta {
        etiqueta: "/ayuda",
        comando: "/ayuda",
        descripcion: "mostrar comandos y atajos",
    },
    ComandoPaleta {
        etiqueta: "/nuevo",
        comando: "/nuevo",
        descripcion: "empezar una conversación nueva",
    },
    ComandoPaleta {
        etiqueta: "/export",
        comando: "/export",
        descripcion: "exportar la conversación a Markdown",
    },
    ComandoPaleta {
        etiqueta: "/salir",
        comando: "/salir",
        descripcion: "salir de la TUI",
    },
];
