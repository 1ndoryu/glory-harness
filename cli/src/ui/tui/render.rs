//! Renderizado de la TUI: caché de filas, ventana visible, layout (cabecera,
//! conversación, prompt, barra de estado) y paleta de comandos. Los bloques
//! visuales viven en `bloques.rs`, el panel lateral en `panel.rs` y la paleta
//! en `paleta.rs`.

use super::bloques::{filas_bienvenida, filas_de_bloque};
use super::cabecera::pintar_cabecera;
use super::entrada::{cursor_en_filas, filas_de_entrada};
use super::paleta::*;
use super::panel::pintar_panel;
use super::popups::{pintar_aprobacion, pintar_paleta, pintar_selector, pintar_sugerencias};
use super::texto::recortar_ancho;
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
    let (razon, diffs, detalle) = (
        ui.razonamiento_visible,
        ui.diffs_visibles,
        ui.detalle,
    );
    let plegado = (
        ui.cache_filas.razonamiento_visible,
        ui.cache_filas.diffs_visibles,
        ui.cache_filas.detalle,
    );
    if ui.cache_filas.ancho != ancho
        || ui.cache_filas.incluidos != cerrados
        || plegado != (razon, diffs, detalle)
    {
        let mut filas: Vec<Line<'static>> = Vec::new();
        for (i, msg) in ui.mensajes[..cerrados].iter().enumerate() {
            if i > 0 {
                filas.push(Line::default());
            }
            filas.extend(filas_de_bloque(msg, ancho, false, razon, diffs, detalle));
        }
        ui.cache_filas = CacheFilas {
            ancho,
            incluidos: cerrados,
            filas,
            razonamiento_visible: razon,
            diffs_visibles: diffs,
            detalle,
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
        cola.extend(filas_de_bloque(
            msg,
            ancho,
            es_ultimo && ui.ocupado,
            ui.razonamiento_visible,
            ui.diffs_visibles,
            ui.detalle,
        ));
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
            Style::default().fg(tenue()),
        )));
    }
    salida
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
fn pintar_mensajes(f: &mut Frame, area: Rect, ui: &mut UiEstado, cabecera: &str) {
    // El ancho de texto = ancho del área menos el borde (2 columnas).
    let ancho_texto = area.width.saturating_sub(2).max(1) as usize;
    let alto_interior = area.height.saturating_sub(2);
    let (visibles, total) = filas_visibles(ui, ancho_texto, alto_interior);
    let titulo = titulo_conversacion(ui, total, visibles.len());
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(borde()))
        .title(Span::styled(titulo, Style::default().fg(tenue())));
    let filas = if visibles.is_empty() && total == 0 {
        // [V71] Sin mensajes todavía: bienvenida con workspace, git, modo y
        // atajos (estilo opencode).
        filas_bienvenida(ui, ancho_texto, cabecera)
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
    /* [V63] El borde, el título del bloque y el prefijo `> ` llevan el color
     * del modo (badge también en el prompt); con el turno en curso el borde
     * pasa a aviso() para señalar actividad. */
    let color = color_modo(&ui.modo);
    let bloque_prompt = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if ui.ocupado { aviso() } else { color }))
        .style(Style::default().bg(panel()))
        .title(Span::styled(
            format!(" {} ", etiqueta_modo(&ui.modo)),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ));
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
    for (i, (contenido, _)) in filas.iter().enumerate().skip(scroll).take(visibles) {
        let prefijo = if i == 0 {
            Span::styled(
                "> ",
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("  ")
        };
        lineas.push(Line::from(vec![
            prefijo,
            Span::styled(contenido.clone(), Style::default().fg(texto())),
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
    // `> `, que ya ocupa 2 columnas del área interior). Con un popup abierto
    // (paleta, selector o aprobación) no se sitúa: el foco está en el popup.
    if !ui.paleta_abierta && ui.selector.is_none() && ui.aprobacion.is_none() {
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
const AYUDA_BARRA: &str = "Enter enviar · Shift+Enter/Ctrl+J: nueva línea · Tab modo · Ctrl+P paleta · /ayuda · PgUp/PgDn/rueda · Esc interrumpe/sale · Ctrl+C sale";
const AYUDA_BARRA_MEDIA: &str = "Enter enviar · Shift+Enter/Ctrl+J: línea · Tab modo · Ctrl+P comandos · PgUp/PgDn o rueda scroll · Esc interrumpe/sale";
const AYUDA_BARRA_CORTA: &str =
    "Enter enviar · Ctrl+J línea · Tab modo · Ctrl+P comandos · PgUp/PgDn · Esc sale";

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
            Style::default().fg(if es_error { error() } else { aviso() }),
        )];
        if let Some(u) = uso_txt {
            if UnicodeWidthStr::width(visible.as_str()) + 5 + UnicodeWidthStr::width(u.as_str())
                <= ancho
            {
                spans.push(Span::styled(format!("  ·  {u}"), Style::default().fg(tenue())));
            }
        }
        Line::from(spans)
    } else if let Some(u) = uso_txt {
        Line::from(Span::styled(u, Style::default().fg(tenue())))
    } else {
        Line::from(Span::styled(ayuda_barra(ancho), Style::default().fg(tenue())))
    };
    f.render_widget(Paragraph::new(barra), area);
}

/// Redibuja la pantalla completa de la TUI. Fondo uniforme primero (para que el
/// color por defecto de la terminal no se vea en los huecos, en Windows a veces
/// pinta azul); luego cabecera, mensajes, prompt, barra de estado y popups
/// (paleta, selector emergente y tarjeta de aprobación).
pub(crate) fn dibujar(f: &mut Frame, ui: &mut UiEstado, cabecera: &str, estado: &str) {
    let area = f.area();
    f.render_widget(
        Block::default().style(Style::default().bg(fondo())),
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

    pintar_cabecera(f, chunks[0], ui, cabecera);
    /* [V71] Panel lateral derecho solo si está activo y hay >= 120 columnas. */
    if ui.panel_lateral && area.width >= 120 {
        let cuerpo = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(60), Constraint::Length(34)])
            .split(chunks[1]);
        pintar_mensajes(f, cuerpo[0], ui, cabecera);
        pintar_panel(f, cuerpo[1], ui);
    } else {
        pintar_mensajes(f, chunks[1], ui, cabecera);
    }
    pintar_prompt(f, chunks[2], ui);
    pintar_barra_estado(f, chunks[3], estado, &ui.uso);
    /* [V75] Sugerencias `/` encima del prompt; los demás popups las tapan. */
    if !ui.paleta_abierta && ui.selector.is_none() && ui.aprobacion.is_none() {
        pintar_sugerencias(f, chunks[2], ui);
    }
    if ui.paleta_abierta {
        pintar_paleta(f, area, ui);
    }
    if ui.selector.is_some() {
        pintar_selector(f, area, ui);
    }
    if ui.aprobacion.is_some() {
        pintar_aprobacion(f, area, ui);
    }
}
