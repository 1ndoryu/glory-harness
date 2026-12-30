//! [V75] Panel lateral derecho de la TUI (`Ctrl+B`, solo con >= 120 columnas)
//! con pestañas `Resumen` · `Archivos` · `Tools` que cambia `Ctrl+T`.
//! Extraído de `bloques.rs` para mantenerlo bajo el tope de líneas efectivas.

use super::bloques::fila_dato;
use super::paleta::*;
use super::render::texto_uso_barra;
use super::texto::*;
use super::*;

/// Archivos tocados que se listan en la pestaña `Archivos` (el resto se cuenta).
const MAX_ARCHIVOS_PANEL: usize = 10;
/// Tools distintas que se listan en la pestaña `Tools` (el resto se cuenta).
const MAX_TOOLS_PANEL: usize = 10;

/// Tira de pestañas del título del panel: la activa resaltada con el color
/// primario y las demás tenues, separadas por `│`.
fn tira_pestanas(activa: usize) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (i, nombre) in TABS_PANEL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("│", Style::default().fg(borde())));
        }
        let estilo = if i == activa {
            Style::default()
                .fg(fondo())
                .bg(primario())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(tenue())
        };
        spans.push(Span::styled(format!(" {nombre} "), estilo));
    }
    Line::from(spans)
}

/// [V75] Panel lateral derecho: pestañas `Resumen` (contexto, uso y tema),
/// `Archivos` (tocados por las tools) y `Tools` (agrupadas por nombre con
/// conteo y estado). `Ctrl+T` cambia de pestaña y `Ctrl+B` lo oculta.
pub(crate) fn pintar_panel(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let activa = ui.panel_tab.min(TABS_PANEL.len() - 1);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(borde()))
        .title(tira_pestanas(activa));
    let ancho = area.width.saturating_sub(2).max(1) as usize;
    let filas = match activa {
        1 => filas_archivos(ui, ancho),
        2 => filas_tools(ui, ancho),
        _ => filas_resumen(ui, ancho),
    };
    f.render_widget(Paragraph::new(filas).block(bloque), area);
}

/// Pestaña `Resumen`: contexto, uso acumulado, tema vigente y modo.
fn filas_resumen(ui: &UiEstado, ancho: usize) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    let ctx = match ui.contexto_pct {
        Some(p) => format!("{p:.0}% {}", barra_contexto(p)),
        None => "—".to_string(),
    };
    let color_ctx = ui.contexto_pct.map_or(tenue(), color_contexto);
    filas.push(fila_dato("contexto", &ctx, color_ctx, ancho));
    let uso = texto_uso_barra(&ui.uso).unwrap_or_else(|| "sin llamadas".to_string());
    filas.push(fila_dato("uso", &uso, tenue(), ancho));
    filas.push(fila_dato("tema", tema_actual().nombre, info(), ancho));
    filas.push(Line::default());
    let modo = format!("{} — {}", etiqueta_modo(&ui.modo), descripcion_modo(&ui.modo));
    filas.push(Line::from(Span::styled(
        recortar_ancho(&format!("  modo {modo}"), ancho),
        Style::default().fg(color_modo(&ui.modo)),
    )));
    filas
}

/// Pestaña `Archivos`: archivos tocados por las tools en la sesión.
fn filas_archivos(ui: &UiEstado, ancho: usize) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    filas.push(Line::from(Span::styled(
        recortar_ancho(&format!("  archivos tocados ({})", ui.archivos.len()), ancho),
        Style::default().fg(texto()).add_modifier(Modifier::BOLD),
    )));
    if ui.archivos.is_empty() {
        filas.push(Line::from(Span::styled(
            recortar_ancho("  (ninguno todavía)", ancho),
            Style::default().fg(tenue()),
        )));
        return filas;
    }
    let ocultos = ui.archivos.len().saturating_sub(MAX_ARCHIVOS_PANEL);
    for ruta in ui.archivos.iter().skip(ocultos) {
        let corta = acortar_ruta(ruta, ancho.saturating_sub(4).max(8));
        filas.push(Line::from(Span::styled(
            recortar_ancho(&format!("  · {corta}"), ancho),
            Style::default().fg(info()),
        )));
    }
    if ocultos > 0 {
        filas.push(Line::from(Span::styled(
            recortar_ancho(&format!("  … {ocultos} anteriores"), ancho),
            Style::default().fg(tenue()),
        )));
    }
    filas
}

/// Suma una tool al resumen por nombre `(tool, ok, error, en curso)`.
fn contar_tool(
    resumen: &mut Vec<(String, usize, usize, usize)>,
    tool: &str,
    estado: ToolEstado,
) {
    let pos = match resumen.iter().position(|(n, ..)| n == tool) {
        Some(p) => p,
        None => {
            resumen.push((tool.to_string(), 0, 0, 0));
            resumen.len() - 1
        }
    };
    let item = &mut resumen[pos];
    match estado {
        ToolEstado::Ok => item.1 += 1,
        ToolEstado::Error => item.2 += 1,
        ToolEstado::EnCurso => item.3 += 1,
    }
}

/// Pestaña `Tools`: tools de la sesión agrupadas por nombre con su conteo y
/// desglose por estado (ok/error/en curso); el color avisa si hay errores.
fn filas_tools(ui: &UiEstado, ancho: usize) -> Vec<Line<'static>> {
    let mut resumen: Vec<(String, usize, usize, usize)> = Vec::new();
    for bloque in &ui.mensajes {
        for t in &bloque.tools {
            contar_tool(&mut resumen, &t.tool, t.estado);
        }
    }
    let mut filas: Vec<Line<'static>> = Vec::new();
    let total: usize = resumen.iter().map(|(_, ok, err, cur)| ok + err + cur).sum();
    filas.push(Line::from(Span::styled(
        recortar_ancho(&format!("  tools de la sesión ({total})"), ancho),
        Style::default().fg(texto()).add_modifier(Modifier::BOLD),
    )));
    if resumen.is_empty() {
        filas.push(Line::from(Span::styled(
            recortar_ancho("  (ninguna todavía)", ancho),
            Style::default().fg(tenue()),
        )));
        return filas;
    }
    for (nombre, ok, err, cur) in resumen.iter().take(MAX_TOOLS_PANEL) {
        let mut cuenta = format!("{nombre} ×{}", ok + err + cur);
        if *ok > 0 {
            cuenta.push_str(&format!(" ✓{ok}"));
        }
        if *err > 0 {
            cuenta.push_str(&format!(" ✗{err}"));
        }
        if *cur > 0 {
            cuenta.push_str(&format!(" →{cur}"));
        }
        let color = if *err > 0 {
            error()
        } else if *cur > 0 {
            aviso()
        } else {
            exito()
        };
        filas.push(Line::from(Span::styled(
            recortar_ancho(&format!("  · {cuenta}"), ancho),
            Style::default().fg(color),
        )));
    }
    if resumen.len() > MAX_TOOLS_PANEL {
        filas.push(Line::from(Span::styled(
            recortar_ancho(
                &format!("  … {} más", resumen.len() - MAX_TOOLS_PANEL),
                ancho,
            ),
            Style::default().fg(tenue()),
        )));
    }
    filas
}

/// Barra de ocupación de contexto de 10 celdas (`████░░░░░░`).
fn barra_contexto(pct: f32) -> String {
    let llenas = ((pct.clamp(0.0, 100.0) / 10.0).round() as usize).min(10);
    format!("{}{}", "█".repeat(llenas), "░".repeat(10 - llenas))
}
