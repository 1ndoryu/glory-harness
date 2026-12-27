//! [059A-15 S2] Split mecánico de `tui.rs`: renderizado (render_markdown_linea/a_lineas/dibujar). Movimiento puro — sin
//! cambios de lógica; el contenido se cortó por rangos del archivo original.
//!
use super::*;

use super::texto::*;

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
        for msg in &ui.mensajes[..cerrados] {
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
            Style::default().fg(Color::DarkGray),
        )));
    }
    salida
}

/// Genera las filas visuales pre-envueltas de UN bloque. `cursor` pinta el
/// indicador ▍ en la cabecera del asistente (bloque en streaming).
fn filas_de_bloque(msg: &Bloque, ancho: usize, cursor: bool) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    match msg.rol {
        Rol::Usuario => {
            filas.push(Line::from(vec![
                Span::styled(
                    "tú ",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("· ", Style::default().fg(Color::DarkGray)),
            ]));
            filas.extend(filas_de_usuario(&msg.cuerpo, ancho));
        }
        Rol::Asistente => {
            let mut cabecera = vec![
                Span::styled(
                    "asistente",
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" · ", Style::default().fg(Color::DarkGray)),
            ];
            if cursor {
                cabecera.push(Span::styled(
                    "▍",
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD),
                ));
            }
            filas.push(Line::from(cabecera));
            filas.extend(filas_de_asistente(&msg.cuerpo, ancho));
            filas.extend(filas_de_tools(&msg.tools, ancho));
        }
    }
    filas
}

/// Filas del cuerpo del usuario: texto gris envuelto con sangría.
fn filas_de_usuario(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        for fila in envolver_con_prefijo(linea_logica, ancho, "  ") {
            filas.push(Line::from(Span::styled(
                fila,
                Style::default().fg(Color::Gray),
            )));
        }
    }
    filas
}

/// Filas del cuerpo del asistente: markdown ligero línea a línea, envuelto
/// por spans para conservar negrita/código cuando una frase cruza de fila.
fn filas_de_asistente(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        let spans = render_markdown_spans(linea_logica);
        filas.extend(envolver_spans(spans, ancho));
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
/// resumen envueltos al ancho disponible. La primera fila lleva `  icono ` y
/// las continuaciones se alinean a 4 columnas (el texto empieza en la misma
/// columna que en la primera fila).
pub(crate) fn filas_de_tools(tools: &[ToolLinea], ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    for t in tools {
        let (icono, color) = match t.estado {
            ToolEstado::EnCurso => (
                Span::styled("→", Style::default().fg(Color::DarkGray)),
                Color::DarkGray,
            ),
            ToolEstado::Ok => (
                Span::styled("✓", Style::default().fg(Color::Green)),
                Color::Green,
            ),
            ToolEstado::Error => (
                Span::styled("✗", Style::default().fg(Color::Red)),
                Color::Red,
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
    }
    filas
}

/// Pinta el layout completo estilo opencode-ligero: cabecera, mensajes con
/// scroll (manual o al final), prompt inferior con borde y barra de estado.
/// [059A-S3] Fila superior: "gh" + cabecera (y el indicador ▍ mientras el
/// worker está ocupado).
fn pintar_cabecera(f: &mut Frame, area: Rect, cabecera: &str, ocupado: bool) {
    let mut spans = vec![
        Span::styled(
            "gh",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(cabecera.to_string(), Style::default().fg(Color::Gray)),
    ];
    if ocupado {
        spans.push(Span::styled(
            "  ▍",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// [059A-S6] Devuelve SOLO las filas visibles `[scroll, scroll+alto)` del
/// historial pre-envuelto, clonando como máximo `alto` filas (la ventana) en
/// vez de todo el historial en cada frame, y el total de filas para clampear
/// el scroll. La caché de bloques cerrados (`sincronizar_cache`) evita además
/// re-envolver todo el historial: antes del fix cada frame costaba O(historial)
/// tanto en envoltura como en clonado (ver plan S6, ítem TUI).
pub(crate) fn filas_visibles(
    ui: &mut UiEstado,
    ancho: usize,
    alto: u16,
) -> (Vec<Line<'static>>, usize) {
    let _cerrados = sincronizar_cache(ui, ancho);
    let cola = filas_abiertas(ui, ancho);
    let cache_len = ui.cache_filas.filas.len();
    let total = cache_len + cola.len();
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

/// [059A-S3] Bloque de mensajes: pre-envuelve a `ancho − 2` y pinta la ventana
/// visible (final automático o manual). Mutar `scroll_manual` para clampearlo
/// al rango real es intencional.
fn pintar_mensajes(f: &mut Frame, area: Rect, ui: &mut UiEstado) {
    // El ancho de texto = ancho del área menos el borde (2 columnas).
    let ancho_texto = area.width.saturating_sub(2).max(1) as usize;
    let alto_interior = area.height.saturating_sub(2);
    let (visibles, total) = filas_visibles(ui, ancho_texto, alto_interior);
    let bloque = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(Span::styled(
            " conversación ",
            Style::default().fg(Color::DarkGray),
        ));
    let filas = if visibles.is_empty() && total == 0 {
        // Sin mensajes todavía: pinta la ayuda de arranque como única fila.
        vec![Line::from(Span::styled(
            "escribe un mensaje y pulsa Enter (o /ayuda).",
            Style::default().fg(Color::DarkGray),
        ))]
    } else {
        visibles
    };
    f.render_widget(Paragraph::new(filas).block(bloque), area);
}

/// [059A-S3] Prompt (entrada): borde, prefijo `> `, texto con desplazamiento
/// horizontal y posición del cursor.
fn pintar_prompt(f: &mut Frame, area: Rect, ui: &UiEstado) {
    let bloque_prompt = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if ui.ocupado {
            Color::Yellow
        } else {
            Color::DarkGray
        }));
    f.render_widget(bloque_prompt, area);
    let area_prompt = Rect {
        x: area.x + 1,
        y: area.y + 1,
        width: area.width.saturating_sub(2),
        height: area.height.saturating_sub(2),
    };

    // Prefijo `> ` + texto con desplazamiento horizontal si excede el ancho.
    let ancho_entrada = area_prompt.width.saturating_sub(2) as usize;
    let (hscroll, col_rel) = prompt_scroll_y_cursor(&ui.entrada, ui.cursor, ancho_entrada);

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "> ",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ))),
        Rect {
            x: area_prompt.x,
            y: area_prompt.y,
            width: 2,
            height: 1,
        },
    );
    let area_entrada = Rect {
        x: area_prompt.x + 2,
        y: area_prompt.y,
        width: ancho_entrada as u16,
        height: area_prompt.height,
    };
    f.render_widget(
        Paragraph::new(ui.entrada.as_str()).scroll((0, hscroll)),
        area_entrada,
    );
    // Cursor: columna relativa dentro del área de texto (sin sumar otra vez
    // el prefijo `> `, que ya está en `area_entrada.x`).
    let max_x = area.x + area.width.saturating_sub(1);
    let col_cursor = (area_entrada.x + col_rel).min(max_x);
    f.set_cursor_position((col_cursor, area_prompt.y));
}

/// Calcula `(hscroll, columna_relativa)` del cursor dentro del área de texto
/// del prompt (sin el prefijo `> `). `ancho` es el ancho en columnas del área
/// de texto. Mantiene el cursor dentro de `[0, ancho - 1]` cuando hay texto.
pub(crate) fn prompt_scroll_y_cursor(entrada: &str, cursor: usize, ancho: usize) -> (u16, u16) {
    let antes: String = entrada.chars().take(cursor).collect();
    let col = UnicodeWidthStr::width(antes.as_str());
    if ancho == 0 {
        return (col.min(u16::MAX as usize) as u16, 0);
    }
    let hscroll = col.saturating_sub(ancho.saturating_sub(1));
    let visible = col.saturating_sub(hscroll).min(ancho - 1);
    (
        hscroll.min(u16::MAX as usize) as u16,
        visible as u16,
    )
}

/// [059A-S3] Barra inferior: ayuda por defecto o el estado actual (errores en
/// rojo, lo demás en amarillo).
fn pintar_barra_estado(f: &mut Frame, area: Rect, estado: &str, uso: &UsoTurno) {
    let mut barra = if estado.is_empty() {
        Line::from(Span::styled(
            "Enter enviar · /ayuda · ↑↓ historial · PgUp/PgDn o rueda scroll · Esc/Ctrl+C sale",
            Style::default().fg(Color::DarkGray),
        ))
    } else {
        let es_error = estado.starts_with('✗');
        Line::from(Span::styled(
            estado.to_string(),
            Style::default().fg(if es_error { Color::Red } else { Color::Yellow }),
        ))
    };
    if uso.llamadas > 0 {
        barra.spans.push(Span::styled(
            format!(
                "  ·  {} tok ↑ / {} tok ↓ ({} llam.)",
                uso.tokens_prompt, uso.tokens_complecion, uso.llamadas
            ),
            Style::default().fg(Color::DarkGray),
        ));
    }
    f.render_widget(Paragraph::new(barra), area);
}

/// Redibuja la pantalla completa de la TUI. Fondo uniforme primero (para que el
/// color por defecto de la terminal no se vea en los huecos, en Windows a veces
/// pinta azul); luego cabecera, mensajes, prompt y barra de estado.
pub(crate) fn dibujar(f: &mut Frame, ui: &mut UiEstado, cabecera: &str, estado: &str) {
    let area = f.area();
    f.render_widget(
        Block::default().style(Style::default().bg(Color::Black)),
        area,
    );

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // cabecera
            Constraint::Min(3),    // mensajes
            Constraint::Length(3), // prompt (borde + 1 fila)
            Constraint::Length(1), // barra de estado
        ])
        .split(area);

    pintar_cabecera(f, chunks[0], cabecera, ui.ocupado);
    pintar_mensajes(f, chunks[1], ui);
    pintar_prompt(f, chunks[2], ui);
    pintar_barra_estado(f, chunks[3], estado, &ui.uso);
}
