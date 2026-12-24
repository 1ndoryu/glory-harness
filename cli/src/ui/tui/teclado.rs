//! [059A-15 S2] Teclado y ratón de la TUI, extraídos de `bucle.rs` para
//! dejar el bucle de UI por debajo del tope de líneas efectivas.

use super::*;

/// [059A-S3] Rueda del ratón: scroll manual (3 líneas por paso). Devuelve
/// `false` si el ratón no aportó nada (para no repintar en vano).
pub(crate) fn manejar_raton(ui: &mut UiEstado, m: crossterm::event::MouseEvent) -> bool {
    match m.kind {
        MouseEventKind::ScrollUp => {
            ui.siguiendo_final = false;
            ui.scroll_manual = ui.scroll_manual.saturating_add(3);
            true
        }

        MouseEventKind::ScrollDown => {
            if ui.scroll_manual > 3 {
                ui.scroll_manual -= 3;
            } else {
                ui.scroll_manual = 0;
                ui.siguiendo_final = true;
            }
            true
        }
        _ => false,
    }
}

/// [059A-S3] Maneja una tecla de la TUI. `Esc`/`Ctrl+C` cortan (fin de
/// sesión); `Enter` envía el texto pendiente por `.await` (no `blocking_send`:
/// esto se ejecuta dentro del runtime y bloqueando paniquea — bug real
/// 02-09-2026). Devuelve `false` para salir del bucle.
pub(crate) async fn manejar_tecla(
    ui: &mut UiEstado,
    historial: &mut [String],
    historial_idx: &mut usize,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    k: crossterm::event::KeyEvent,
) -> bool {
    match k.code {
        KeyCode::Enter => {
            let texto = std::mem::take(&mut ui.entrada);
            ui.cursor = 0;
            if !texto.trim().is_empty() {
                let _ = tx_entrada.send(texto).await;
            }
        }
        KeyCode::Backspace => ui.retroceder(),
        KeyCode::Left => ui.cursor = ui.cursor.saturating_sub(1),
        KeyCode::Right => ui.cursor = (ui.cursor + 1).min(ui.entrada.chars().count()),
        KeyCode::Home => ui.cursor = 0,
        KeyCode::End => ui.cursor = ui.entrada.chars().count(),
        KeyCode::Esc => return false,
        KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::CONTROL) && c == 'c' => {
            return false;
        }
        KeyCode::Up => {
            // Si el historial está vacío, `get` devuelve None y no ocurre
            // nada (el check externo era redundante).
            *historial_idx = historial_idx.saturating_sub(1);
            if let Some(prev) = historial.get(*historial_idx) {
                ui.entrada = prev.clone();
                ui.cursor = ui.entrada.chars().count();
            }
        }
        KeyCode::Down => historial_abajo(ui, historial, historial_idx),
        KeyCode::PageUp => {
            ui.siguiendo_final = false;
            ui.scroll_manual = ui.scroll_manual.saturating_add(10);
        }
        KeyCode::PageDown => {
            if ui.scroll_manual > 10 {
                ui.scroll_manual -= 10;
            } else {
                ui.scroll_manual = 0;
                ui.siguiendo_final = true;
            }
        }
        KeyCode::Char(c) => ui.insertar(c),
        _ => {}
    }
    true
}

/// `↓`: avanza en el historial de entrada o vuelve al texto vacío al final.
fn historial_abajo(ui: &mut UiEstado, historial: &[String], historial_idx: &mut usize) {
    if *historial_idx + 1 < historial.len() {
        *historial_idx += 1;
        if let Some(sig) = historial.get(*historial_idx) {
            ui.entrada = sig.clone();
            ui.cursor = ui.entrada.chars().count();
        }
    } else {
        *historial_idx = historial.len();
        ui.entrada.clear();
        ui.cursor = 0;
    }
}
