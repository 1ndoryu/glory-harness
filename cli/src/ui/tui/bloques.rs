//! Bloques visuales de la conversación (usuario, asistente, tools y diff).
//! Separado de `render.rs` para mantener el layout y la caché de filas bajo el
//! tope de líneas efectivas.

use super::paleta::*;
use super::texto::*;
use super::*;

/// Tope de líneas de diff que se pintan por tool (el resto se resume).
const MAX_DIFF_LINEAS: usize = 60;

/// Genera las filas visuales pre-envueltas de UN bloque. `cursor` pinta el
/// indicador ▍ en la cabecera del asistente (bloque en streaming).
pub(crate) fn filas_de_bloque(msg: &Bloque, ancho: usize, cursor: bool) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    match msg.rol {
        Rol::Usuario => {
            filas.push(Line::from(vec![
                Span::styled("▌ ", Style::default().fg(PRIMARIO).bg(PANEL)),
                Span::styled(
                    "tú",
                    Style::default()
                        .fg(PRIMARIO)
                        .bg(PANEL)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(TENUE).bg(PANEL)),
            ]));
            filas.extend(filas_de_usuario(&msg.cuerpo, ancho));
        }
        Rol::Asistente => {
            let mut cabecera = vec![
                Span::styled(
                    "asistente",
                    Style::default()
                        .fg(EXITO)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(TENUE)),
            ];
            if cursor {
                cabecera.push(Span::styled(
                    " ▍",
                    Style::default()
                        .fg(EXITO)
                        .add_modifier(Modifier::BOLD),
                ));
            }
            filas.push(Line::from(cabecera));
            filas.extend(filas_de_asistente(&msg.cuerpo, ancho));
            filas.extend(filas_de_tools(&msg.tools, ancho));
        }
        Rol::Aviso => {
            filas.push(Line::from(vec![
                Span::styled("· ", Style::default().fg(INFO)),
                Span::styled(
                    "aviso",
                    Style::default().fg(INFO).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(TENUE)),
            ]));
            filas.extend(filas_de_texto(&msg.cuerpo, ancho, TENUE));
        }
        Rol::Error => {
            filas.push(Line::from(vec![
                Span::styled(
                    "✗ ",
                    Style::default().fg(ERROR).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "error",
                    Style::default().fg(ERROR).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(TENUE)),
            ]));
            filas.extend(filas_de_texto(&msg.cuerpo, ancho, ERROR));
        }
    }
    filas
}

/// Filas de un bloque de texto del sistema (aviso o error): texto envuelto al
/// ancho útil con sangría de 2 columnas y el color del bloque.
fn filas_de_texto(cuerpo: &str, ancho: usize, color: Color) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        for fila in envolver_linea(linea_logica, ancho_util) {
            filas.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(fila, Style::default().fg(color)),
            ]));
        }
    }
    filas
}

/// Filas del cuerpo del usuario: barra izquierda `▌` en color primario,
/// fondo de panel y texto envuelto al ancho útil.
fn filas_de_usuario(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::from(Span::styled(
                "▌",
                Style::default().fg(PRIMARIO).bg(PANEL),
            )));
            continue;
        }
        for fila in envolver_linea(linea_logica, ancho_util) {
            filas.push(Line::from(vec![
                Span::styled("▌ ", Style::default().fg(PRIMARIO).bg(PANEL)),
                Span::styled(fila, Style::default().fg(TEXTO).bg(PANEL)),
            ]));
        }
    }
    filas
}

/// Filas del cuerpo del asistente: markdown ligero línea a línea, envuelto
/// por spans para conservar negrita/código, con sangría de 2 columnas.
fn filas_de_asistente(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        let spans = render_markdown_spans(linea_logica);
        for fila in envolver_spans(spans, ancho_util) {
            let mut spans = vec![Span::raw("  ")];
            spans.extend(fila.spans);
            filas.push(Line::from(spans));
        }
    }
    filas
}

/// Fila de una tool: primera con `  icono `, continuaciones con 4 espacios
/// para alinear el texto en la misma columna.
fn fila_tool(icono: &Span<'static>, color: Color, fila: String, primera: bool) -> Line<'static> {
    if primera {
        Line::from(vec![
            Span::raw("  "),
            icono.clone(),
            Span::raw(" "),
            Span::styled(fila, Style::default().fg(color)),
        ])
    } else {
        Line::from(vec![
            Span::raw("    "),
            Span::styled(fila, Style::default().fg(color)),
        ])
    }
}

/// Filas de las tools de un bloque del asistente: icono de estado, nombre y
/// resumen envueltos al ancho disponible, más el diff si la tool lo trajo.
pub(crate) fn filas_de_tools(tools: &[ToolLinea], ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    for t in tools {
        let (icono, color) = match t.estado {
            ToolEstado::EnCurso => (
                Span::styled("→", Style::default().fg(TENUE)),
                TENUE,
            ),
            ToolEstado::Ok => (
                Span::styled("✓", Style::default().fg(EXITO)),
                EXITO,
            ),
            ToolEstado::Error => (
                Span::styled("✗", Style::default().fg(ERROR)),
                ERROR,
            ),
        };
        let texto = if let Some(r) = &t.resumen {
            format!("{} {}", t.tool, r)
        } else {
            t.tool.clone()
        };
        let ancho_util = ancho.saturating_sub(4).max(1);
        let mut primera = true;
        for linea in texto.lines() {
            let filas_texto = if linea.is_empty() {
                vec![String::new()]
            } else {
                envolver_linea(linea, ancho_util)
            };
            for fila in filas_texto {
                filas.push(fila_tool(&icono, color, fila, primera));
                primera = false;
            }
        }
        if primera {
            filas.push(fila_tool(&icono, color, String::new(), true));
        }
        if let Some(diff) = &t.diff {
            filas.extend(filas_de_diff(diff, ancho));
        }
    }
    filas
}

/// Estilo de una línea de diff según su prefijo (unified diff).
fn estilo_diff(linea: &str) -> Style {
    if linea.starts_with("+++") || linea.starts_with("---") {
        Style::default().fg(TEXTO).add_modifier(Modifier::BOLD)
    } else if linea.starts_with('+') {
        Style::default()
            .fg(DIFF_AGREGADO)
            .bg(DIFF_FONDO_AGREGADO)
    } else if linea.starts_with('-') {
        Style::default()
            .fg(DIFF_ELIMINADO)
            .bg(DIFF_FONDO_ELIMINADO)
    } else if linea.starts_with("@@") {
        Style::default()
            .fg(DIFF_CONTEXTO)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(DIFF_CONTEXTO)
    }
}

/// Filas de un diff: líneas `+` verdes, `-` rojas, `@@` azuladas y contexto
/// tenue, envueltas al ancho útil y con tope de líneas.
fn filas_de_diff(diff: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(4).max(1);
    let lineas: Vec<&str> = diff.lines().collect();
    for linea in lineas.iter().take(MAX_DIFF_LINEAS) {
        let estilo = estilo_diff(linea);
        let filas_texto = if linea.is_empty() {
            vec![String::new()]
        } else {
            envolver_linea(linea, ancho_util)
        };
        for fila in filas_texto {
            filas.push(Line::from(vec![
                Span::raw("    "),
                Span::styled(fila, estilo),
            ]));
        }
    }
    if lineas.len() > MAX_DIFF_LINEAS {
        filas.push(Line::from(Span::styled(
            format!("    … {} líneas más", lineas.len() - MAX_DIFF_LINEAS),
            Style::default().fg(TENUE),
        )));
    }
    filas
}
