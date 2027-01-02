//! [V109] Niveles de detalle de la TUI (`/detalle compacto|intermedio|completo`,
//! `Ctrl+E`): cuánto se despliega de cada tool (argumentos, salida y diff).
//! El nivel se persiste junto al tema para las próximas sesiones; `GLORY_DETALLE`
//! lo fuerza al arrancar y los tests usan `GLORY_DETALLE_ARCHIVO`.

use super::bloques::prefijos_tool;
use super::paleta::*;
use super::texto::envolver_linea;
use super::*;

/// Niveles en el orden del ciclo de `Ctrl+E` y de `/detalle`.
pub(crate) const NIVELES_DETALLE: &[&str] = &["compacto", "intermedio", "completo"];

/// Topes de filas desplegadas por tool en cada nivel (el resto se resume con
/// `… N líneas más` para que una salida enorme no tape la conversación).
const MAX_ARGS_INTERMEDIO: usize = 2;
const MAX_ARGS_COMPLETO: usize = 12;
const MAX_SALIDA_INTERMEDIO: usize = 4;
const MAX_SALIDA_COMPLETO: usize = 16;

/// Nivel de detalle de las tools en los bloques del asistente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum DetalleNivel {
    /// Solo icono, nombre y resumen de cada tool (diff plegado salvo `Ctrl+D`).
    #[default]
    Compacto,
    /// Añade argumentos en una línea y las primeras líneas de la salida.
    Intermedio,
    /// Argumentos con sangría, salida extensa y diff desplegado.
    Completo,
}

impl DetalleNivel {
    pub(crate) fn nombre(self) -> &'static str {
        match self {
            Self::Compacto => "compacto",
            Self::Intermedio => "intermedio",
            Self::Completo => "completo",
        }
    }

    /// Acepta el nombre sin distinguir mayúsculas ni espacios sobrantes.
    pub(crate) fn desde_nombre(texto: &str) -> Option<Self> {
        match texto.trim().to_lowercase().as_str() {
            "compacto" => Some(Self::Compacto),
            "intermedio" => Some(Self::Intermedio),
            "completo" => Some(Self::Completo),
            _ => None,
        }
    }

    /// Siguiente nivel del ciclo de `Ctrl+E`.
    pub(crate) fn siguiente(self) -> Self {
        match self {
            Self::Compacto => Self::Intermedio,
            Self::Intermedio => Self::Completo,
            Self::Completo => Self::Compacto,
        }
    }

    /// Texto corto para la barra de estado al cambiar de nivel.
    pub(crate) fn descripcion(self) -> &'static str {
        match self {
            Self::Compacto => "solo nombre y resumen de cada tool",
            Self::Intermedio => "argumentos y salida breve",
            Self::Completo => "argumentos, salida y diff desplegados",
        }
    }
}

/// Ruta del archivo de detalle: `GLORY_DETALLE_ARCHIVO` si está definido
/// (tests y portabilidad) o `detalle` junto a la BD de la app (como `tema`).
fn ruta_detalle() -> Option<std::path::PathBuf> {
    if let Some(ruta) = std::env::var_os("GLORY_DETALLE_ARCHIVO") {
        return Some(std::path::PathBuf::from(ruta));
    }
    crate::persistencia_sqlite::PersistenciaSqlite::ruta_bd_app()
        .and_then(|bd| bd.parent().map(|dir| dir.join("detalle")))
}

/// Nivel guardado por `/detalle` o `Ctrl+E`; `None` si no hay archivo válido.
pub(crate) fn detalle_guardado() -> Option<DetalleNivel> {
    let ruta = ruta_detalle()?;
    let texto = std::fs::read_to_string(ruta).ok()?;
    DetalleNivel::desde_nombre(&texto)
}

/// Persiste el nivel elegido para las próximas sesiones.
pub(crate) fn guardar_detalle(nivel: DetalleNivel) -> Result<(), String> {
    let ruta = ruta_detalle()
        .ok_or_else(|| "sin directorio de app (APPDATA/HOME ausente)".to_string())?;
    if let Some(dir) = ruta.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&ruta, format!("{}\n", nivel.nombre())).map_err(|e| e.to_string())
}

/// Nivel inicial de la TUI: `GLORY_DETALLE` manda si está definido (si es
/// inválido queda `compacto`); si no, el guardado; si no, `compacto`.
pub(crate) fn iniciar_detalle() -> DetalleNivel {
    if let Ok(pedido) = std::env::var("GLORY_DETALLE") {
        if !pedido.trim().is_empty() {
            return DetalleNivel::desde_nombre(&pedido).unwrap_or_default();
        }
    }
    detalle_guardado().unwrap_or_default()
}

/// Filas de los argumentos de una tool según el nivel: JSON compacto en una
/// línea (`intermedio`) o con sangría (`completo`), envuelto al ancho útil.
pub(crate) fn filas_argumentos(
    valor: &serde_json::Value,
    ancho: usize,
    agrupada: bool,
    detalle: DetalleNivel,
) -> Vec<Line<'static>> {
    let texto = if detalle == DetalleNivel::Completo {
        serde_json::to_string_pretty(valor).unwrap_or_default()
    } else {
        serde_json::to_string(valor).unwrap_or_default()
    };
    let tope = if detalle == DetalleNivel::Completo {
        MAX_ARGS_COMPLETO
    } else {
        MAX_ARGS_INTERMEDIO
    };
    filas_con_etiqueta("↳ args", &texto, ancho, agrupada, tope, tenue())
}

/// Filas de la salida de una tool según el nivel (`intermedio` recorta a las
/// primeras líneas; `completo` despliega hasta `MAX_SALIDA_COMPLETO`).
pub(crate) fn filas_salida(
    salida: &str,
    resumen: Option<&str>,
    ancho: usize,
    agrupada: bool,
    detalle: DetalleNivel,
) -> Vec<Line<'static>> {
    let contenido = salida.trim_end();
    // Si la salida es exactamente el resumen ya visible, no se repite.
    if contenido.trim().is_empty() || Some(contenido.trim()) == resumen.map(str::trim) {
        return Vec::new();
    }
    let tope = if detalle == DetalleNivel::Completo {
        MAX_SALIDA_COMPLETO
    } else {
        MAX_SALIDA_INTERMEDIO
    };
    filas_con_etiqueta("↳ salida", contenido, ancho, agrupada, tope, texto())
}

/// Filas de un bloque de detalle (`↳ etiqueta contenido`): la etiqueta en
/// color de info, el contenido envuelto al ancho útil con colgante alineado y
/// un tope de filas (`… N líneas más`). En anchos mínimos no se pinta.
fn filas_con_etiqueta(
    etiqueta: &str,
    contenido: &str,
    ancho: usize,
    agrupada: bool,
    tope: usize,
    color: Color,
) -> Vec<Line<'static>> {
    if contenido.trim().is_empty() || ancho < 24 {
        return Vec::new();
    }
    let (_, sangria) = prefijos_tool(agrupada);
    let prefijo = format!("{sangria}{etiqueta} ");
    let colgante = format!(
        "{sangria}{}",
        " ".repeat(UnicodeWidthStr::width(etiqueta) + 1)
    );
    let ancho_util = ancho
        .saturating_sub(UnicodeWidthStr::width(prefijo.as_str()))
        .max(1);
    let mut filas = Vec::new();
    let mut emitidas = 0usize;
    let mut consumidas = 0usize;
    let total = contenido.lines().count();
    'lineas: for linea in contenido.lines() {
        let trozos = if linea.is_empty() {
            vec![String::new()]
        } else {
            envolver_linea(linea, ancho_util)
        };
        for trozo in trozos {
            if emitidas >= tope {
                break 'lineas;
            }
            let fila = if emitidas == 0 {
                Line::from(vec![
                    Span::styled(prefijo.clone(), Style::default().fg(info())),
                    Span::styled(trozo, Style::default().fg(color)),
                ])
            } else {
                Line::from(vec![
                    Span::raw(colgante.clone()),
                    Span::styled(trozo, Style::default().fg(color)),
                ])
            };
            filas.push(fila);
            emitidas += 1;
        }
        consumidas += 1;
    }
    if consumidas < total {
        let restantes = total - consumidas;
        let aviso = if restantes == 1 {
            format!("{sangria}… 1 línea más")
        } else {
            format!("{sangria}… {restantes} líneas más")
        };
        filas.push(Line::from(Span::styled(
            aviso,
            Style::default().fg(tenue()),
        )));
    }
    filas
}
