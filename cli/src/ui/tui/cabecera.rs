//! [V63] Cabecera de la TUI: logo `gh`, badge de modo con color, modelo y
//! ruta del workspace, rama git y `%` de contexto. La ruta se acorta o se
//! omite para que el indicador de actividad `▍` nunca se pierda (80 y 120
//! columnas). Extraída de `render.rs` para mantener ambos bajo el tope de
//! líneas efectivas.

use super::paleta::*;
use super::texto::{acortar_cabecera, texto_cabecera};
use super::*;

/// Columnas reservadas al indicador `  ▍` cuando el worker está ocupado.
const RESERVA_INDICADOR: usize = 3;
/// Columnas mínimas para `modelo · ruta` antes de sacrificar la rama git o
/// el `%` de contexto (el badge de modo nunca se quita).
const MIN_CABECERA: usize = 10;

/// Spans de la cabecera para un ancho dado (puro: lo cubren los tests).
/// Orden: `gh`, badge del modo, `modelo · ruta` (acortada), rama git, `rz`
/// (si `/modelo` fijó razonamiento), `%` de contexto y el indicador `▍` si
/// el worker está ocupado.
pub(crate) fn spans_cabecera(ui: &UiEstado, cabecera: &str, ancho: usize) -> Vec<Span<'static>> {
    /* [V68] `/modelo` sustituye el prefijo `modelo` de `modelo · ruta`; la
     * ruta (y el resto de la cabecera) se conserva tal cual. */
    let con_modelo = ui.modelo.as_ref().map(|modelo| {
        let ruta = cabecera.split_once(" · ").map(|(_, r)| r).unwrap_or("");
        if ruta.is_empty() {
            modelo.clone()
        } else {
            format!("{modelo} · {ruta}")
        }
    });
    let cabecera = con_modelo.as_deref().unwrap_or(cabecera);
    let etiqueta = etiqueta_modo(&ui.modo);
    // `gh` (2) + espacio (1) + ` ETIQUETA ` (ancho + 2) + espacio (1).
    let fijo = 6 + UnicodeWidthStr::width(etiqueta);
    let reserva = if ui.ocupado { RESERVA_INDICADOR } else { 0 };
    let disponible = ancho.saturating_sub(fijo + reserva);
    if disponible < MIN_CABECERA {
        // Terminal muy estrecha: solo logo y texto recortado, sin badge.
        return vec![
            Span::styled(
                "gh",
                Style::default()
                    .fg(primario())
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                texto_cabecera(cabecera, ancho, false),
                Style::default().fg(tenue()),
            ),
        ];
    }
    let mut piezas: Vec<(String, Color)> = Vec::new();
    let mut ancho_piezas = 0usize;
    if let Some(rama) = &ui.git {
        let texto = format!("git:{rama}");
        ancho_piezas += 2 + UnicodeWidthStr::width(texto.as_str());
        piezas.push((texto, info()));
    }
    if let Some(nivel) = &ui.razonamiento {
        let texto = format!("rz:{nivel}");
        ancho_piezas += 2 + UnicodeWidthStr::width(texto.as_str());
        piezas.push((texto, tenue()));
    }
    if let Some(pct) = ui.contexto_pct {
        let texto = format!("ctx {:.0}%", pct);
        ancho_piezas += 2 + UnicodeWidthStr::width(texto.as_str());
        piezas.push((texto, color_contexto(pct)));
    }
    // Si el ancho aprieta se sacrifican primero el % de contexto y luego la
    // rama git; la ruta ya se acorta sola en `acortar_cabecera`.
    while ancho_piezas + MIN_CABECERA > disponible {
        let Some((texto, _)) = piezas.pop() else {
            break;
        };
        ancho_piezas = ancho_piezas.saturating_sub(2 + UnicodeWidthStr::width(texto.as_str()));
    }
    let util = disponible.saturating_sub(ancho_piezas);
    let texto = acortar_cabecera(cabecera, util);
    let mut spans = vec![
        Span::styled(
            "gh",
            Style::default()
                .fg(primario())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            format!(" {etiqueta} "),
            Style::default()
                .fg(fondo())
                .bg(color_modo(&ui.modo))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(texto, Style::default().fg(tenue())),
    ];
    for (texto, color) in piezas {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(texto, Style::default().fg(color)));
    }
    if ui.ocupado {
        spans.push(Span::styled(
            "  ▍",
            Style::default()
                .fg(aviso())
                .add_modifier(Modifier::BOLD),
        ));
    }
    spans
}

/// Pinta la cabecera en la fila superior (1 línea).
pub(crate) fn pintar_cabecera(f: &mut Frame, area: Rect, ui: &UiEstado, cabecera: &str) {
    let spans = spans_cabecera(ui, cabecera, area.width as usize);
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
