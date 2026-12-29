//! Renderizado de la TUI: caché de filas, ventana visible, layout (cabecera,
//! conversación, prompt, barra de estado) y paleta de comandos. Los bloques
//! visuales viven en `bloques.rs` y la paleta en `paleta.rs`.

use super::bloques::filas_de_bloque;
use super::entrada::{cursor_en_filas, filas_de_entrada};
use super::paleta::*;
use super::texto::{recortar_ancho, texto_cabecera};
use super::*;

/// [059A-S6] Asegura que `cache_filas` cubra los bloques cerrados para `ancho`
/// (los bloques cerrados nunca mutan; cada cambio ocurre en el último bloque
/// mientras está abierto o al hacer push de uno nuevo). Devuelve cuántos
/// bloques quedaron en el prefijo cacheado.
pub(crate) fn sincronizar_cache(ui: &mut UiEstado, ancho: usize) -> usize {
    let n = ui.mensajes.len();
    // El prefijo cerrado son todos los bloques salvo el último cuando es un
    // asistente en streaming: ese se re-envuelve entero por frame porque crece
    // token a token; el resto nunca muta una vez cerrado.
    let cerrados = match (ui.ocupado, ui.mensajes.last()) {
        (true, Some(b)) if b.rol == Rol::Asistente => n - 1,
        _ => n,
    };
    if ui.cache_filas.ancho != ancho || ui.cache_filas.incluidos != cerrados {
        let mut filas: Vec<Line<'static>> = Vec::new();
        for (i, msg) in ui.mensajes[..cerrados].iter().enumerate() {
            if i > 0 {
                filas.push(Line::default());
            }
            filas.extend(filas_de_bloque(msg, ancho, false));
        }
        ui.cache_filas = CacheFilas {
            ancho,
            incluidos: cerrados,
            filas,
        };
    }
    cerrados
}

/// [059A-S6] Filas de la cola abierta (bloques tras el prefijo cacheado): como
/// máximo el asistente en streaming, que crece y se re-envuelve por frame.
pub(crate) fn filas_abiertas(ui: &UiEstado, ancho: usize) -> Vec<Line<'static>> {
    let mut cola: Vec<Line<'static>> = Vec::new();
    let n = ui.mensajes.len();
    let inicio = ui.cache_filas.incluidos;
    for (i, msg) in ui.mensajes[inicio..].iter().enumerate() {
        // El cursor ▍ solo pinta en el último bloque del chat, de asistente,
        // mientras el worker está ocupado (misma regla que antes del fix).
        let es_ultimo = inicio + i + 1 == n;
        if inicio + i > 0 {
            cola.push(Line::default());
        }
        cola.extend(filas_de_bloque(msg, ancho, es_ultimo && ui.ocupado));
    }
    cola
}

/// Convierte el historial visible en `Line`s ya pre-envueltas (una por fila
/// visual), listas para renderizar con `Paragraph` SIN wrap (el ancho se
/// respeta en `envolver_*`). Devuelve TODAS las filas (contrato de tests); la
/// ruta de render real usa `filas_visibles`, acotada a la ventana.
#[cfg(test)]
pub(crate) fn a_lineas(ui: &mut UiEstado, ancho: usize) -> Vec<Line<'static>> {
    let _cerrados = sincronizar_cache(ui, ancho);
    let mut salida: Vec<Line<'static>> = Vec::with_capacity(ui.cache_filas.filas.len() + 8);
    salida.extend(ui.cache_filas.filas.iter().cloned());
    salida.extend(filas_abiertas(ui, ancho));
    if salida.is_empty() {
        salida.push(Line::from(Span::styled(
            "escribe un mensaje y pulsa Enter (o /ayuda).",
            Style::default().fg(TENUE),
        )));
    }
    salida
}

/// Fila superior: `gh` + cabecera recortada al ancho (y el indicador ▍
/// mientras el worker está ocupado, siempre visible aunque la ruta no quepa).
fn pintar_cabecera(f: &mut Frame, area: Rect, cabecera: &str, ocupado: bool) {
    let visible = texto_cabecera(cabecera, area.width as usize, ocupado);
    let mut spans = vec![
        Span::styled(
            "gh",
            Style::default()
                .fg(PRIMARIO)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(visible, Style::default().fg(TENUE)),
    ];
    if ocupado {
        spans.push(Span::styled(
            "  ▍",
            Style::default()
                .fg(AVISO)
                .add_modifier(Modifier::BOLD),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// [059A-S6] Devuelve SOLO las filas visibles `[scroll, scroll+alto)` del
/// historial pre-envuelto, clonando como máximo `alto` filas (la ventana) en
/// vez de todo el historial en cada frame, y el total de filas para clampear
/// el scroll. La caché de bloques cerrados (`sincronizar_cache`) evita además
/// re-envolver todo el historial.
pub(crate) fn filas_visibles(
    ui: &mut UiEstado,
    ancho: usize,
    alto: u16,
) -> (Vec<Line<'static>>, usize) {
    let _cerrados = sincronizar_cache(ui, ancho);
    let cola = filas_abiertas(ui, ancho);
    let cache_len = ui.cache_filas.filas.len();
    let total = cache_len + cola.len();
    ui.alto_visible = alto;
    if total == 0 {
        return (Vec::new(), 0);
    }
    let alto = alto as usize;
    let max_scroll = total.saturating_sub(alto);
    let max_scroll_u16 = max_scroll.min(u16::MAX as usize) as u16;
    ui.max_scroll = max_scroll_u16;
    let scroll = if ui.siguiendo_final {
        max_scroll
    } else {
        ui.scroll_manual = ui.scroll_manual.min(max_scroll_u16);
        ui.scroll_manual as usize
    };
    let hasta = (scroll + alto).min(total);
    let mut vis: Vec<Line<'static>> = Vec::with_capacity(hasta - scroll);
    for idx in scroll..hasta {
        let fila = if idx < cache_len {
            &ui.cache_filas.filas[idx]
        } else {
            &cola[idx - cache_len]
        };
        vis.push(fila.clone());
    }
    (vis, total)
}

/// Bloque de mensajes: pre-envuelve a `ancho − 2` y pinta la ventana visible
/// (final automático o manual). Mutar `scroll_manual` para clampearlo al rango
/// real es intencional.
fn pintar_mensajes(f: &mut Frame, area: Rect, ui: &mut UiEstado) {
    // El ancho de texto = ancho del área menos el borde (2 columnas).
    let ancho_texto = area.width.saturating_sub(2).max(1) as usize;
    let alto_interior = area.height.saturating_sub(2);
    let (visibles, total) = filas_visibles(ui, ancho_texto, alto_interior);
    let titulo = titulo_conversacion(ui, total, visibles.len());
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDE))
        .title(Span::styled(titulo, Style::default().fg(TENUE)));
    let filas = if visibles.is_empty() && total == 0 {
        // Sin mensajes todavía: pinta la ayuda de arranque como única fila.
        vec![Line::from(Span::styled(
            "escribe un mensaje y pulsa Enter (o /ayuda).",
            Style::default().fg(TENUE),
        ))]
    } else {
        visibles
    };
    f.render_widget(Paragraph::new(filas).block(bloque), area);
}

/// Título del bloque de conversación: ` conversación ` cuando seguimos el
/// final; si el usuario se desplazó hacia arriba, indica cuántas filas quedan
/// por debajo (o que está desplazado) y el atajo para volver al final.
pub(crate) fn titulo_conversacion(ui: &UiEstado, total: usize, visibles: usize) -> String {
    if ui.siguiendo_final || total <= visibles {
        return " conversación ".to_string();
    }
    let abajo = total.saturating_sub(ui.scroll_manual as usize + visibles);
    if abajo > 0 {
        format!(" conversación · ↓ {abajo} filas abajo · Ctrl+Alt+G ")
    } else {
        " conversación · ↑ desplazado · Ctrl+Alt+G ".to_string()
    }
}

/// Máximo de filas visibles del prompt multilínea (más allá se desplaza en
/// vertical siguiendo al cursor).
const MAX_PROMPT_FILAS: usize = 6;

/// Alto del bloque del prompt para la entrada actual: borde + filas visibles
/// (1..=MAX_PROMPT_FILAS) + borde. `ancho_area` es el ancho total del área.
pub(crate) fn alto_prompt(entrada: &str, ancho_area: u16) -> u16 {
    let ancho_texto = ancho_area.saturating_sub(4).max(1) as usize;
    let filas = filas_de_entrada(entrada, ancho_texto).len();
    2 + filas.clamp(1, MAX_PROMPT_FILAS) as u16
}

/// Prompt (entrada multilínea): borde, prefijo `> ` en la primera fila y dos
/// espacios de sangría en las continuaciones, texto envuelto por ancho visual
/// (corte duro) con desplazamiento vertical si supera `MAX_PROMPT_FILAS` y
/// cursor en la fila/columna del carácter.
fn pintar_prompt(f: &mut Frame, area: Rect, ui: &mut UiEstado) {
    let bloque_prompt = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if ui.ocupado {
            AVISO
        } else {
            BORDE
        }))
        .style(Style::default().bg(PANEL));
    f.render_widget(bloque_prompt, area);
    let ancho_texto = area.width.saturating_sub(4).max(1) as usize;
    ui.ancho_entrada = ancho_texto;
    let filas = filas_de_entrada(&ui.entrada, ancho_texto);
    let (fila_cursor, col_cursor) = cursor_en_filas(&filas, ui.cursor);
    let visibles = MAX_PROMPT_FILAS.min(filas.len().max(1));
    let scroll = if filas.len() > visibles {
        fila_cursor
            .saturating_sub(visibles - 1)
            .min(filas.len() - visibles)
    } else {
        0
    };
    let mut lineas: Vec<Line<'static>> = Vec::with_capacity(visibles);
    for (i, (texto, _)) in filas.iter().enumerate().skip(scroll).take(visibles) {
        let prefijo = if i == 0 {
            Span::styled(
                "> ",
                Style::default()
                    .fg(PRIMARIO)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("  ")
        };
        lineas.push(Line::from(vec![
            prefijo,
            Span::styled(texto.clone(), Style::default().fg(TEXTO)),
        ]));
    }
    let interior = Rect {
        x: area.x + 1,
        y: area.y + 1,
        width: area.width.saturating_sub(2),
        height: area.height.saturating_sub(2),
    };
    f.render_widget(Paragraph::new(lineas), interior);
    // Cursor en la fila/columna del carácter (sin sumar otra vez el prefijo
    // `> `, que ya ocupa 2 columnas del área interior). Con la paleta abierta
    // no se sitúa (ratatui lo oculta): el foco está en el popup.
    if !ui.paleta_abierta {
        let max_x = area.x + area.width.saturating_sub(2);
        let x = (area.x + 3 + col_cursor as u16).min(max_x);
        let y = area.y + 1 + (fila_cursor - scroll) as u16;
        f.set_cursor_position((x, y));
    }
}

/// Texto de uso de la sesión para la barra: tokens ↑/↓, caché del proveedor
/// (si la reportó) y llamadas al LLM. `None` si aún no hubo llamadas.
pub(crate) fn texto_uso_barra(uso: &UsoTurno) -> Option<String> {
    if uso.llamadas == 0 {
        return None;
    }
    let cache = if uso.tokens_cache > 0 {
        format!(" · {} % caché", (uso.cache_ratio() * 100.0).round() as u32)
    } else {
        String::new()
    };
    Some(format!(
        "{} tok ↑ / {} tok ↓{} · {} llam.",
        uso.tokens_prompt, uso.tokens_complecion, cache, uso.llamadas
    ))
}

/// Ayuda de teclas de la barra inferior: versión completa cuando cabe, media
/// (≤ 120 columnas) y corta (≤ 80 columnas); por debajo de la corta se recorta
/// con `…` para no cortar una palabra a medias en el borde.
const AYUDA_BARRA: &str = "Enter enviar · Shift+Enter o Ctrl+J: nueva línea · Ctrl+P comandos · /ayuda · PgUp/PgDn o rueda scroll · Esc interrumpe/sale · Ctrl+C sale";
const AYUDA_BARRA_MEDIA: &str = "Enter enviar · Shift+Enter/Ctrl+J: línea · Ctrl+P comandos · /ayuda · PgUp/PgDn o rueda scroll · Esc interrumpe/sale";
const AYUDA_BARRA_CORTA: &str =
    "Enter enviar · Ctrl+J línea · Ctrl+P comandos · /ayuda · PgUp/PgDn · Esc sale";

/// Texto de ayuda de la barra para un ancho dado.
pub(crate) fn ayuda_barra(ancho: usize) -> String {
    if UnicodeWidthStr::width(AYUDA_BARRA) <= ancho {
        AYUDA_BARRA.to_string()
    } else if UnicodeWidthStr::width(AYUDA_BARRA_MEDIA) <= ancho {
        AYUDA_BARRA_MEDIA.to_string()
    } else if UnicodeWidthStr::width(AYUDA_BARRA_CORTA) <= ancho {
        AYUDA_BARRA_CORTA.to_string()
    } else {
        recortar_ancho(AYUDA_BARRA_CORTA, ancho)
    }
}

/// Barra inferior: estado transitorio (errores en rojo, lo demás en amarillo),
/// uso de la sesión o ayuda de teclas. El uso sustituye a la ayuda en cuanto
/// hay llamadas (ayuda + uso no caben en 80/120 columnas y el uso quedaba
/// cortado); con estado visible, el uso solo se añade si cabe entero.
fn pintar_barra_estado(f: &mut Frame, area: Rect, estado: &str, uso: &UsoTurno) {
    let uso_txt = texto_uso_barra(uso);
    let ancho = area.width as usize;
    let barra = if !estado.is_empty() {
        let es_error = estado.starts_with('✗');
        let visible = recortar_ancho(estado, ancho);
        let mut spans = vec![Span::styled(
            visible.clone(),
            Style::default().fg(if es_error { ERROR } else { AVISO }),
        )];
        if let Some(u) = uso_txt {
            if UnicodeWidthStr::width(visible.as_str()) + 5 + UnicodeWidthStr::width(u.as_str())
                <= ancho
            {
                spans.push(Span::styled(format!("  ·  {u}"), Style::default().fg(TENUE)));
            }
        }
        Line::from(spans)
    } else if let Some(u) = uso_txt {
        Line::from(Span::styled(u, Style::default().fg(TENUE)))
    } else {
        Line::from(Span::styled(ayuda_barra(ancho), Style::default().fg(TENUE)))
    };
    f.render_widget(Paragraph::new(barra), area);
}

/// Paleta de comandos (`Ctrl+P`) centrada sobre la conversación, con pie de
/// teclas para navegarla.
fn pintar_paleta(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let ancho = area.width.clamp(20, 64);
    let alto = (COMANDOS_PALETA.len() as u16 + 3).min(area.height);
    let x = area.x + area.width.saturating_sub(ancho) / 2;
    let y = area.y + area.height.saturating_sub(alto) / 2;
    let popup = Rect {
        x,
        y,
        width: ancho,
        height: alto,
    };
    f.render_widget(Clear, popup);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(BORDE_ACTIVO))
        .style(Style::default().bg(PANEL))
        .title(Span::styled(
            " comandos ",
            Style::default()
                .fg(PRIMARIO)
                .add_modifier(Modifier::BOLD),
        ));
    let mut filas = Vec::new();
    for (i, cmd) in COMANDOS_PALETA.iter().enumerate() {
        let estilo = if i == ui.paleta_idx {
            Style::default()
                .fg(FONDO)
                .bg(PRIMARIO)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(TEXTO).bg(PANEL)
        };
        filas.push(Line::from(Span::styled(
            format!(" {:<10} {}", cmd.etiqueta, cmd.descripcion),
            estilo,
        )));
    }
    let pie = recortar_ancho(
        " ↑↓ mover · Enter ejecutar · Esc cerrar",
        ancho.saturating_sub(2) as usize,
    );
    filas.push(Line::from(Span::styled(
        pie,
        Style::default().fg(TENUE).bg(PANEL),
    )));
    f.render_widget(Paragraph::new(filas).block(bloque), popup);
}

/// Redibuja la pantalla completa de la TUI. Fondo uniforme primero (para que el
/// color por defecto de la terminal no se vea en los huecos, en Windows a veces
/// pinta azul); luego cabecera, mensajes, prompt, barra de estado y paleta.
pub(crate) fn dibujar(f: &mut Frame, ui: &mut UiEstado, cabecera: &str, estado: &str) {
    let area = f.area();
    f.render_widget(
        Block::default().style(Style::default().bg(FONDO)),
        area,
    );

    let alto_prompt = alto_prompt(&ui.entrada, area.width);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),           // cabecera
            Constraint::Min(3),              // mensajes
            Constraint::Length(alto_prompt), // prompt (borde + filas + borde)
            Constraint::Length(1),           // barra de estado
        ])
        .split(area);

    pintar_cabecera(f, chunks[0], cabecera, ui.ocupado);
    pintar_mensajes(f, chunks[1], ui);
    pintar_prompt(f, chunks[2], ui);
    pintar_barra_estado(f, chunks[3], estado, &ui.uso);
    if ui.paleta_abierta {
        pintar_paleta(f, area, ui);
    }
}
