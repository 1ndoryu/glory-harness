//! Paleta, temas y comandos de la TUI. Los colores parten del tema oscuro
//! `opencode` (`data/referencias-cli/opencode`,
//! `packages/tui/src/theme/assets/opencode.json`) con RGB fijos para que la
//! TUI se vea igual en terminales de 256 colores o truecolor y no dependa del
//! esquema del sistema. [V75] añade los temas `claro` y `contraste` (se
//! eligen con `GLORY_TEMA` al arrancar o `/tema` en caliente) y colores de
//! diff verde/rojo claros. [V79] `/tema` persiste la elección en un archivo
//! junto a la BD de la app para las próximas sesiones.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Conjunto de colores de la TUI (`oscuro`, `claro` o `contraste`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tema {
    pub nombre: &'static str,
    pub primario: Color,
    pub error: Color,
    pub aviso: Color,
    pub exito: Color,
    pub info: Color,
    pub texto: Color,
    pub tenue: Color,
    pub fondo: Color,
    pub panel: Color,
    pub borde: Color,
    pub borde_activo: Color,
    pub diff_agregado: Color,
    pub diff_eliminado: Color,
    pub diff_contexto: Color,
    pub diff_fondo_agregado: Color,
    pub diff_fondo_eliminado: Color,
}

/// Tema oscuro por defecto (base `opencode`, diffs verde/rojo claros).
const OSCURO: Tema = Tema {
    nombre: "oscuro",
    primario: Color::Rgb(0xfa, 0xb2, 0x83),
    error: Color::Rgb(0xe0, 0x6c, 0x75),
    aviso: Color::Rgb(0xf5, 0xa7, 0x42),
    exito: Color::Rgb(0x7f, 0xd8, 0x8f),
    info: Color::Rgb(0x56, 0xb6, 0xc2),
    texto: Color::Rgb(0xee, 0xee, 0xee),
    tenue: Color::Rgb(0x80, 0x80, 0x80),
    fondo: Color::Rgb(0x0a, 0x0a, 0x0a),
    panel: Color::Rgb(0x14, 0x14, 0x14),
    borde: Color::Rgb(0x48, 0x48, 0x48),
    borde_activo: Color::Rgb(0x60, 0x60, 0x60),
    diff_agregado: Color::Rgb(0x7e, 0xe7, 0x87),
    diff_eliminado: Color::Rgb(0xff, 0x7b, 0x72),
    diff_contexto: Color::Rgb(0x82, 0x8b, 0xb8),
    diff_fondo_agregado: Color::Rgb(0x12, 0x2a, 0x1c),
    diff_fondo_eliminado: Color::Rgb(0x33, 0x17, 0x1a),
};

/// Tema claro para terminales de fondo blanco.
const CLARO: Tema = Tema {
    nombre: "claro",
    primario: Color::Rgb(0xb4, 0x53, 0x09),
    error: Color::Rgb(0xcf, 0x22, 0x2e),
    aviso: Color::Rgb(0x9a, 0x67, 0x00),
    exito: Color::Rgb(0x1a, 0x7f, 0x37),
    info: Color::Rgb(0x09, 0x69, 0xda),
    texto: Color::Rgb(0x1f, 0x23, 0x28),
    tenue: Color::Rgb(0x6e, 0x77, 0x81),
    fondo: Color::Rgb(0xff, 0xff, 0xff),
    panel: Color::Rgb(0xf6, 0xf8, 0xfa),
    borde: Color::Rgb(0xd0, 0xd7, 0xde),
    borde_activo: Color::Rgb(0x09, 0x69, 0xda),
    diff_agregado: Color::Rgb(0x11, 0x63, 0x29),
    diff_eliminado: Color::Rgb(0xa4, 0x0e, 0x26),
    diff_contexto: Color::Rgb(0x57, 0x60, 0x6a),
    diff_fondo_agregado: Color::Rgb(0xda, 0xfb, 0xe1),
    diff_fondo_eliminado: Color::Rgb(0xff, 0xeb, 0xe9),
};

/// Tema de alto contraste (fondo negro puro y acentos saturados).
const CONTRASTE: Tema = Tema {
    nombre: "contraste",
    primario: Color::Rgb(0xff, 0xd7, 0x00),
    error: Color::Rgb(0xff, 0x55, 0x55),
    aviso: Color::Rgb(0xff, 0xaa, 0x00),
    exito: Color::Rgb(0x00, 0xff, 0x7f),
    info: Color::Rgb(0x00, 0xff, 0xff),
    texto: Color::Rgb(0xff, 0xff, 0xff),
    tenue: Color::Rgb(0xc0, 0xc0, 0xc0),
    fondo: Color::Rgb(0x00, 0x00, 0x00),
    panel: Color::Rgb(0x10, 0x10, 0x10),
    borde: Color::Rgb(0x9e, 0x9e, 0x9e),
    borde_activo: Color::Rgb(0xff, 0xff, 0xff),
    diff_agregado: Color::Rgb(0x00, 0xff, 0x7f),
    diff_eliminado: Color::Rgb(0xff, 0x55, 0x55),
    diff_contexto: Color::Rgb(0xdd, 0xdd, 0xdd),
    diff_fondo_agregado: Color::Rgb(0x00, 0x33, 0x00),
    diff_fondo_eliminado: Color::Rgb(0x3a, 0x00, 0x00),
};

/// Temas disponibles en el orden de `/tema` (`oscuro` es el índice 0).
pub(crate) const TEMAS: &[Tema] = &[OSCURO, CLARO, CONTRASTE];

/// Índice del tema vigente (atómico: la UI es un solo hilo y los tests
/// comparten proceso).
static TEMA_ACTUAL: AtomicUsize = AtomicUsize::new(0);

/// Tema vigente de la TUI.
#[must_use]
pub(crate) fn tema_actual() -> &'static Tema {
    &TEMAS[TEMA_ACTUAL.load(Ordering::Relaxed).min(TEMAS.len() - 1)]
}

/// Tema por nombre (sin distinguir mayúsculas), o `None` si no existe.
#[must_use]
pub(crate) fn tema_por_nombre(nombre: &str) -> Option<&'static Tema> {
    let buscado = nombre.trim().to_lowercase();
    TEMAS.iter().find(|t| t.nombre == buscado)
}

/// Fija el tema vigente por nombre; devuelve el nombre canónico o `None`.
pub(crate) fn fijar_tema(nombre: &str) -> Option<&'static str> {
    let tema = tema_por_nombre(nombre)?;
    let idx = TEMAS.iter().position(|t| t.nombre == tema.nombre)?;
    TEMA_ACTUAL.store(idx, Ordering::Relaxed);
    Some(tema.nombre)
}

/// Nombres de los temas disponibles para `/tema` y la ayuda.
#[must_use]
pub(crate) fn nombres_tema() -> Vec<&'static str> {
    TEMAS.iter().map(|t| t.nombre).collect()
}

/// [V79] Ruta del archivo de tema: `GLORY_TEMA_ARCHIVO` si está definido
/// (tests y portabilidad) o `tema` junto a la BD de la app.
fn ruta_tema() -> Option<std::path::PathBuf> {
    if let Some(ruta) = std::env::var_os("GLORY_TEMA_ARCHIVO") {
        return Some(std::path::PathBuf::from(ruta));
    }
    crate::persistencia_sqlite::PersistenciaSqlite::ruta_bd_app()
        .and_then(|bd| bd.parent().map(|dir| dir.join("tema")))
}

/// [V79] Tema guardado por `/tema`; `None` si no hay archivo o no es válido.
fn tema_guardado() -> Option<String> {
    let ruta = ruta_tema()?;
    let texto = std::fs::read_to_string(ruta).ok()?;
    tema_por_nombre(texto.trim()).map(|t| t.nombre.to_string())
}

/// [V79] Persiste el tema elegido con `/tema` para las próximas sesiones.
pub(crate) fn guardar_tema(nombre: &str) -> Result<(), String> {
    let ruta = ruta_tema()
        .ok_or_else(|| "sin directorio de app (APPDATA/HOME ausente)".to_string())?;
    if let Some(dir) = ruta.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&ruta, format!("{nombre}\n")).map_err(|e| e.to_string())
}

/// Lee el tema inicial de la TUI: `GLORY_TEMA` manda si está definido (si es
/// inválido queda `oscuro`); si no, el guardado por `/tema`; si no, `oscuro`.
pub(crate) fn iniciar_tema() -> &'static str {
    let pedido = std::env::var("GLORY_TEMA")
        .ok()
        .filter(|valor| !valor.trim().is_empty());
    let nombre = pedido.or_else(tema_guardado).unwrap_or_default();
    if let Some(nombre) = fijar_tema(&nombre) {
        return nombre;
    }
    TEMA_ACTUAL.store(0, Ordering::Relaxed);
    TEMAS[0].nombre
}

/// Color primario del tema vigente (acento, prompt y títulos).
#[must_use]
pub(crate) fn primario() -> Color {
    tema_actual().primario
}

/// Color de error del tema vigente.
#[must_use]
pub(crate) fn error() -> Color {
    tema_actual().error
}

/// Color de aviso/actividad del tema vigente.
#[must_use]
pub(crate) fn aviso() -> Color {
    tema_actual().aviso
}

/// Color de éxito del tema vigente.
#[must_use]
pub(crate) fn exito() -> Color {
    tema_actual().exito
}

/// Color informativo (rutas, enlaces) del tema vigente.
#[must_use]
pub(crate) fn info() -> Color {
    tema_actual().info
}

/// Color de texto normal del tema vigente.
#[must_use]
pub(crate) fn texto() -> Color {
    tema_actual().texto
}

/// Color tenue (secundario) del tema vigente.
#[must_use]
pub(crate) fn tenue() -> Color {
    tema_actual().tenue
}

/// Fondo general de la pantalla.
#[must_use]
pub(crate) fn fondo() -> Color {
    tema_actual().fondo
}

/// Fondo de paneles y del prompt.
#[must_use]
pub(crate) fn panel() -> Color {
    tema_actual().panel
}

/// Color de bordes en reposo.
#[must_use]
pub(crate) fn borde() -> Color {
    tema_actual().borde
}

/// Color de bordes activos (popups y selección).
#[must_use]
pub(crate) fn borde_activo() -> Color {
    tema_actual().borde_activo
}

/// Color de las líneas agregadas de un diff (verde claro).
#[must_use]
pub(crate) fn diff_agregado() -> Color {
    tema_actual().diff_agregado
}

/// Color de las líneas eliminadas de un diff (rojo claro).
#[must_use]
pub(crate) fn diff_eliminado() -> Color {
    tema_actual().diff_eliminado
}

/// Color del contexto de un diff.
#[must_use]
pub(crate) fn diff_contexto() -> Color {
    tema_actual().diff_contexto
}

/// Fondo de las líneas agregadas de un diff.
#[must_use]
pub(crate) fn diff_fondo_agregado() -> Color {
    tema_actual().diff_fondo_agregado
}

/// Fondo de las líneas eliminadas de un diff.
#[must_use]
pub(crate) fn diff_fondo_eliminado() -> Color {
    tema_actual().diff_fondo_eliminado
}

/// [V75] Pestañas del panel lateral en el orden de `Ctrl+T`.
pub(crate) const TABS_PANEL: &[&str] = &["Resumen", "Archivos", "Tools"];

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
        "plan" => info(),
        "autonomo" => exito(),
        "meta" => aviso(),
        _ => primario(),
    }
}

/// [V63] Color del indicador `ctx N%`: tenue mientras sobra ventana, aviso
/// pasada la mitad y error cerca del límite de compactación.
#[must_use]
pub(crate) fn color_contexto(pct: f32) -> Color {
    if pct >= 85.0 {
        error()
    } else if pct >= 60.0 {
        aviso()
    } else {
        tenue()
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
  /salir · /nuevo · /modo [plan|predeterminado|autonomo]  (Tab alterna)
  /modelo [proveedor modelo [razonamiento]] · /sesiones [id]
  /plan ver · /plan aprobar|descartar · /undo  plan y checkpoint
  /export [archivo] · /tema [nombre]  volcar a Markdown / tema
  /detalle [compacto|intermedio|completo]  detalle de tools (Ctrl+E)
  /compactar [instrucción] · /ayuda  resumir / ayuda
modos (badge y color del prompt; Tab alterna):
  PRED predeterminado · PLAN propone · AUTO ejecuta sin preguntar
atajos:
  Tab alterna el modo · Enter envía · Shift+Enter o Ctrl+J: nueva línea
  ↑↓ historial/líneas · / sugiere comandos · Ctrl+P paleta · PgUp/PgDn/rueda
  Ctrl+R razonamiento · Ctrl+D diffs · Ctrl+E detalle · Ctrl+B panel
  Ctrl+T pestaña · Ctrl+G inicio · Ctrl+Alt+G final
  Esc interrumpe (o sale) · Ctrl+C sale";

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
        etiqueta: "/compactar",
        comando: "/compactar",
        descripcion: "resumir la conversación y seguir desde el resumen",
    },
    ComandoPaleta {
        etiqueta: "/tema",
        comando: "/tema",
        descripcion: "cambiar el tema (oscuro, claro, contraste)",
    },
    ComandoPaleta {
        etiqueta: "/detalle",
        comando: "/detalle",
        descripcion: "detalle de tools (Ctrl+E alterna)",
    },
    ComandoPaleta {
        etiqueta: "/salir",
        comando: "/salir",
        descripcion: "salir de la TUI",
    },
];

/// [V75] Índices de `COMANDOS_PALETA` que completan el texto tecleado cuando
/// la entrada es un `/` sin espacios (autocompletado estilo opencode).
#[must_use]
pub(crate) fn sugerencias_para(entrada: &str) -> Vec<usize> {
    let texto = entrada.trim_start();
    if !texto.starts_with('/') || texto.chars().any(char::is_whitespace) {
        return Vec::new();
    }
    COMANDOS_PALETA
        .iter()
        .enumerate()
        .filter(|(_, c)| c.comando.starts_with(texto))
        .map(|(i, _)| i)
        .collect()
}

/// [V75] ¿El comando se completa con un espacio para escribir argumentos?
#[must_use]
pub(crate) fn comando_lleva_args(comando: &str) -> bool {
    matches!(
        comando,
        "/modo" | "/modelo" | "/export" | "/sesiones" | "/plan" | "/tema" | "/detalle" | "/compactar"
    )
}
