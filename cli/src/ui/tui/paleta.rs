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

/// [V63] Modos de sesión que la TUI ofrece en `/modo` y en el ciclo de `Tab`
/// (mismo orden del ciclo). `meta` no entra: es un modo de un solo turno.
pub(crate) const MODOS_TUI: &[&str] = &["predeterminado", "plan", "autonomo"];

/// [V63] Etiqueta corta del badge de modo (4 letras para que quepa en 80
/// columnas junto al modelo, la rama y el `%` de contexto).
#[must_use]
pub(crate) fn etiqueta_modo(modo: &str) -> &'static str {
    match modo {
        "plan" => "PLAN",
        "autonomo" => "AUTO",
        "meta" => "META",
        _ => "PRED",
    }
}

/// [V63] Color del badge y del prompt por modo: `plan` cian (propone sin
/// aplicar), `autonomo` verde (no pregunta), `predeterminado` naranja del
/// tema (pide aprobación en acciones sensibles) y `meta` amarillo.
#[must_use]
pub(crate) fn color_modo(modo: &str) -> Color {
    match modo {
        "plan" => INFO,
        "autonomo" => EXITO,
        "meta" => AVISO,
        _ => PRIMARIO,
    }
}

/// [V63] Color del indicador `ctx N%`: tenue mientras sobra ventana, aviso
/// pasada la mitad y error cerca del límite de compactación.
#[must_use]
pub(crate) fn color_contexto(pct: f32) -> Color {
    if pct >= 85.0 {
        ERROR
    } else if pct >= 60.0 {
        AVISO
    } else {
        TENUE
    }
}

/// [V63] Descripción de un modo para el aviso de `/modo` y `/ayuda`.
#[must_use]
pub(crate) fn descripcion_modo(modo: &str) -> &'static str {
    match modo {
        "plan" => "propone cambios sin aplicarlos hasta /plan aprobar",
        "autonomo" => "ejecuta sin pedir aprobación",
        "predeterminado" => "pide aprobación en acciones sensibles",
        "meta" => "solo lectura en un turno",
        _ => "modo desconocido (se trata como predeterminado)",
    }
}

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
  /salir   termina la sesión (Esc sin turno o Ctrl+C)
  /nuevo   reinicia la conversación (historial limpio)
  /modo [plan|predeterminado|autonomo]  ver o cambiar (Tab alterna)
  /modelo [proveedor modelo [razonamiento]]  elegir modelo y razonamiento
  /sesiones [id]  retomar una conversación guardada
  /plan ver · /plan aprobar|descartar · /undo  plan y checkpoint
  /export [archivo]  vuelca la conversación a Markdown
  /ayuda   muestra esta ayuda
modos (badge y color del prompt; Tab alterna):
  PRED predeterminado · PLAN propone · AUTO ejecuta sin preguntar
atajos:
  Tab alterna el modo · Enter envía · Shift+Enter o Ctrl+J: nueva línea
  ↑↓ historial/líneas · Ctrl+P paleta · PgUp/PgDn o rueda: scroll
  Ctrl+R razonamiento · Ctrl+D diffs · Ctrl+B panel lateral (>=120)
  Ctrl+G inicio · Ctrl+Alt+G final · Esc interrumpe (o sale) · Ctrl+C sale";

/// Comandos slash que entiende el worker de la TUI (`worker.rs`), en el orden
/// de la paleta (`Ctrl+P`): los de modo y plan primero, luego el resto.
pub(crate) const COMANDOS_PALETA: &[ComandoPaleta] = &[
    ComandoPaleta {
        etiqueta: "/ayuda",
        comando: "/ayuda",
        descripcion: "mostrar comandos y atajos",
    },
    ComandoPaleta {
        etiqueta: "/modo",
        comando: "/modo",
        descripcion: "ver o cambiar el modo (Tab alterna)",
    },
    ComandoPaleta {
        etiqueta: "/plan",
        comando: "/plan",
        descripcion: "ver la propuesta del modo plan",
    },
    ComandoPaleta {
        etiqueta: "/plan aprobar",
        comando: "/plan aprobar",
        descripcion: "aplicar la propuesta (deja checkpoint)",
    },
    ComandoPaleta {
        etiqueta: "/plan descartar",
        comando: "/plan descartar",
        descripcion: "descartar la propuesta sin aplicar",
    },
    ComandoPaleta {
        etiqueta: "/modelo",
        comando: "/modelo",
        descripcion: "elegir proveedor/modelo y razonamiento",
    },
    ComandoPaleta {
        etiqueta: "/sesiones",
        comando: "/sesiones",
        descripcion: "retomar una conversación guardada",
    },
    ComandoPaleta {
        etiqueta: "/undo",
        comando: "/undo",
        descripcion: "revertir el último plan aprobado",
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
