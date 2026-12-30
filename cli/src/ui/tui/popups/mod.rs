//! [V68] Popups de la TUI: paleta de comandos (`Ctrl+P`), selector emergente
//! (`/modelo`, `/sesiones`), tarjeta interactiva de aprobación (`y`/`a`/`n`)
//! y [V75] sugerencias `/` de la entrada. Extraídos de `render.rs` para
//! mantener ambos bajo el tope de líneas efectivas; `dibujar` los llama
//! encima del layout base.

use super::paleta::*;
use super::texto::{envolver_linea, recortar_ancho};
use super::*;

/// Rectángulo centrado del tamaño pedido, recortado al área disponible.
fn popup_centrado(area: Rect, ancho: u16, alto: u16) -> Rect {
    let ancho = ancho.min(area.width);
    let alto = alto.min(area.height);
    let x = area.x + area.width.saturating_sub(ancho) / 2;
    let y = area.y + area.height.saturating_sub(alto) / 2;
    Rect {
        x,
        y,
        width: ancho,
        height: alto,
    }
}

/// Paleta de comandos (`Ctrl+P`) centrada sobre la conversación, con pie de
/// teclas para navegarla.
pub(crate) fn pintar_paleta(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let ancho = area.width.clamp(20, 64);
    let alto = (COMANDOS_PALETA.len() as u16 + 3).min(area.height);
    let popup = popup_centrado(area, ancho, alto);
    f.render_widget(Clear, popup);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(borde_activo()))
        .style(Style::default().bg(panel()))
        .title(Span::styled(
            " comandos ",
            Style::default()
                .fg(primario())
                .add_modifier(Modifier::BOLD),
        ));
    let mut filas = Vec::new();
    for (i, cmd) in COMANDOS_PALETA.iter().enumerate() {
        let estilo = if i == ui.paleta_idx {
            Style::default()
                .fg(fondo())
                .bg(primario())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(texto()).bg(panel())
        };
        filas.push(Line::from(Span::styled(
            format!(" {:<16} {}", cmd.etiqueta, cmd.descripcion),
            estilo,
        )));
    }
    let pie = recortar_ancho(
        " ↑↓ mover · Enter ejecutar · Esc cerrar",
        ancho.saturating_sub(2) as usize,
    );
    filas.push(Line::from(Span::styled(
        pie,
        Style::default().fg(tenue()).bg(panel()),
    )));
    f.render_widget(Paragraph::new(filas).block(bloque), popup);
}

/// Filas visibles del selector emergente (sin borde ni pie).
const MAX_FILAS_SELECTOR: usize = 10;

/// [V68] Selector emergente (`/modelo`, `/sesiones`): lista con la opción
/// activa resaltada, ventana de filas si no cabe entera y pie de teclas.
pub(crate) fn pintar_selector(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let Some(sel) = ui.selector.as_ref() else {
        return;
    };
    let ancho = area.width.saturating_sub(4).min(76);
    let max_filas = MAX_FILAS_SELECTOR.min(sel.opciones.len().max(1));
    let alto = (max_filas as u16 + 3).min(area.height);
    let popup = popup_centrado(area, ancho, alto);
    f.render_widget(Clear, popup);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(borde_activo()))
        .style(Style::default().bg(panel()))
        .title(Span::styled(
            format!(" {} ", sel.titulo),
            Style::default()
                .fg(primario())
                .add_modifier(Modifier::BOLD),
        ));
    let interior = ancho.saturating_sub(2) as usize;
    let inicio = sel
        .idx
        .saturating_sub(max_filas.saturating_sub(1))
        .min(sel.opciones.len().saturating_sub(max_filas));
    let mut filas = Vec::new();
    for (i, op) in sel.opciones.iter().enumerate().skip(inicio).take(max_filas) {
        let estilo = if i == sel.idx {
            Style::default()
                .fg(fondo())
                .bg(primario())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(texto()).bg(panel())
        };
        let mut linea = format!(" {}", recortar_ancho(&op.etiqueta, interior.saturating_sub(1)));
        if !op.detalle.is_empty() {
            let usado = UnicodeWidthStr::width(linea.as_str());
            let resto = interior.saturating_sub(usado + 3);
            if resto > 4 {
                linea.push_str("  ");
                linea.push_str(&recortar_ancho(&op.detalle, resto));
            }
        }
        filas.push(Line::from(Span::styled(linea, estilo)));
    }
    let pie = recortar_ancho(" ↑↓ mover · Enter elegir · Esc cerrar", interior);
    filas.push(Line::from(Span::styled(
        pie,
        Style::default().fg(tenue()).bg(panel()),
    )));
    f.render_widget(Paragraph::new(filas).block(bloque), popup);
}

/// [V75] Sugerencias `/` de la entrada (estilo opencode): lista flotante
/// encima del prompt con la opción activa resaltada, ventana de filas si no
/// cabe y pie de teclas.
pub(crate) fn pintar_sugerencias(f: &mut Frame, prompt: Rect, ui: &UiEstado) {
    let indices = ui.sugerencias();
    if indices.is_empty() || prompt.y < 4 {
        return;
    }
    let espacio = (prompt.y - 3) as usize;
    let visibles = indices.len().min(espacio);
    let activo = ui.sugerencia_idx.min(indices.len() - 1);
    let inicio = activo
        .saturating_sub(visibles.saturating_sub(1))
        .min(indices.len() - visibles);
    let margen = if prompt.width >= 30 { 2 } else { 1 };
    let ancho = prompt
        .width
        .saturating_sub(margen * 2)
        .clamp(24, 64)
        .min(prompt.width.saturating_sub(margen));
    let alto = visibles as u16 + 3;
    let area = Rect {
        x: prompt.x + margen,
        y: prompt.y - alto,
        width: ancho,
        height: alto,
    };
    f.render_widget(Clear, area);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(borde_activo()))
        .style(Style::default().bg(panel()))
        .title(Span::styled(
            " sugerencias ",
            Style::default().fg(primario()).add_modifier(Modifier::BOLD),
        ));
    let interior = ancho.saturating_sub(2) as usize;
    let mut filas: Vec<Line<'static>> = Vec::new();
    for (pos, idx) in indices.iter().enumerate().skip(inicio).take(visibles) {
        let cmd = &COMANDOS_PALETA[*idx];
        let estilo = if pos == activo {
            Style::default()
                .fg(fondo())
                .bg(primario())
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(texto()).bg(panel())
        };
        let etiqueta = format!(" {:<16}", cmd.etiqueta);
        let resto = interior.saturating_sub(UnicodeWidthStr::width(etiqueta.as_str()) + 1);
        let linea = if resto > 6 {
            format!("{etiqueta} {}", recortar_ancho(cmd.descripcion, resto))
        } else {
            etiqueta
        };
        filas.push(Line::from(Span::styled(
            recortar_ancho(&linea, interior),
            estilo,
        )));
    }
    let pie = recortar_ancho(
        " ↑↓ mover · Tab completar · Enter ejecutar · Esc ocultar",
        interior,
    );
    filas.push(Line::from(Span::styled(
        pie,
        Style::default().fg(tenue()).bg(panel()),
    )));
    f.render_widget(Paragraph::new(filas).block(bloque), area);
}

/// Filas de vista previa de la tarjeta de aprobación (tope para no tapar la
/// conversación).
const MAX_FILAS_PREVIEW: usize = 8;

/// [V68] Líneas de vista previa de los argumentos de una tool para la
/// tarjeta de aprobación: `clave: valor` con líneas largas envueltas (diff
/// incluido) y un tope de filas con aviso de lo que queda oculto.
pub(crate) fn preview_aprobacion(argumentos: &serde_json::Value, ancho: usize) -> Vec<String> {
    let ancho = ancho.max(12);
    let mut todas: Vec<String> = match argumentos {
        serde_json::Value::Object(mapa) => {
            let mut filas = Vec::new();
            for (clave, valor) in mapa {
                filas.extend(lineas_de_campo(clave, valor, ancho));
            }
            filas
        }
        otro => envolver_linea(&otro.to_string(), ancho),
    };
    if todas.is_empty() {
        todas.push("(sin argumentos)".to_string());
    }
    if todas.len() > MAX_FILAS_PREVIEW {
        let resto = todas.len() - (MAX_FILAS_PREVIEW - 1);
        todas.truncate(MAX_FILAS_PREVIEW - 1);
        todas.push(format!("… ({resto} líneas más)"));
    }
    todas
}

/// Filas `clave: valor` de un campo de los argumentos, con las líneas del
/// valor (diff incluido) envueltas al ancho y las continuaciones sangradas.
fn lineas_de_campo(clave: &str, valor: &serde_json::Value, ancho: usize) -> Vec<String> {
    let plano = match valor {
        serde_json::Value::String(s) => s.clone(),
        otro => otro.to_string(),
    };
    if plano.is_empty() {
        return vec![format!("{clave}:")];
    }
    let mut filas = Vec::new();
    for (i, cruda) in plano.lines().enumerate() {
        let prefijo = if i == 0 { format!("{clave}: ") } else { "  ".to_string() };
        filas.extend(envolver_linea(&format!("{prefijo}{cruda}"), ancho));
    }
    filas
}

/// [V68] Tarjeta interactiva de aprobación: tool y clase, vista previa de
/// los argumentos (comando/diff) y teclas `y` una vez · `a` sesión · `n`
/// rechazar · `Esc` cancelar (la petición sigue pendiente).
pub(crate) fn pintar_aprobacion(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let Some(p) = ui.aprobacion.as_ref() else {
        return;
    };
    let ancho = area.width.saturating_sub(4).min(76);
    let interior = ancho.saturating_sub(2) as usize;
    let preview = preview_aprobacion(&p.argumentos, interior.saturating_sub(2));
    let alto = (preview.len() as u16 + 5).min(area.height);
    let popup = popup_centrado(area, ancho, alto);
    f.render_widget(Clear, popup);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(aviso()))
        .style(Style::default().bg(panel()))
        .title(Span::styled(
            " permiso requerido ",
            Style::default().fg(aviso()).add_modifier(Modifier::BOLD),
        ));
    let mut filas = Vec::new();
    filas.push(Line::from(Span::styled(
        format!(
            " {}",
            recortar_ancho(
                &format!("{} · clase {}", p.tool, p.clasificacion),
                interior.saturating_sub(1)
            )
        ),
        Style::default().fg(texto()).add_modifier(Modifier::BOLD),
    )));
    for linea in &preview {
        filas.push(Line::from(Span::styled(
            format!(" {}", recortar_ancho(linea, interior.saturating_sub(1))),
            Style::default().fg(tenue()),
        )));
    }
    filas.push(Line::from(vec![
        Span::styled(
            " [y]",
            Style::default().fg(exito()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" permitir una vez  ", Style::default().fg(texto())),
        Span::styled(
            "[a]",
            Style::default().fg(info()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" permitir siempre (sesión)", Style::default().fg(texto())),
    ]));
    filas.push(Line::from(vec![
        Span::styled(
            " [n]",
            Style::default().fg(error()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" rechazar         ", Style::default().fg(texto())),
        Span::styled(
            "[Esc]",
            Style::default().fg(aviso()).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" cancelar (sigue pendiente)", Style::default().fg(texto())),
    ]));
    f.render_widget(Paragraph::new(filas).block(bloque), popup);
}
