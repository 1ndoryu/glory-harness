//! [059A-15 S2] Teclado y ratón de la TUI, extraídos de `bucle.rs` para
//! dejar el bucle de UI por debajo del tope de líneas efectivas.

use super::*;
use super::entrada::{fin_de_linea, inicio_de_linea, mover_cursor_fila};

/// [059A-S3] Rueda del ratón: scroll manual (3 líneas por paso). Devuelve
/// `false` si el ratón no aportó nada (para no repintar en vano).
pub(crate) fn manejar_raton(ui: &mut UiEstado, m: crossterm::event::MouseEvent) -> bool {
    match m.kind {
        MouseEventKind::ScrollUp => {
            ui.scroll_arriba(3);
            true
        }

        MouseEventKind::ScrollDown => {
            ui.scroll_abajo(3);
            true
        }
        _ => false,
    }
}

/// [059A-S3] Maneja una tecla de la TUI. `Esc` con un turno en curso lo
/// interrumpe (como opencode) sin cerrar la sesión; `Esc` sin turno y
/// `Ctrl+C` cortan (fin de sesión). `Enter` envía el texto pendiente por
/// `.await` (no `blocking_send`: esto se ejecuta dentro del runtime y
/// bloqueando paniquea — bug real 02-09-2026). Devuelve `false` para salir
/// del bucle.
pub(crate) async fn manejar_tecla(
    ui: &mut UiEstado,
    historial: &mut [String],
    historial_idx: &mut usize,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    tx_cancelar: &tokio::sync::mpsc::Sender<()>,
    k: crossterm::event::KeyEvent,
) -> bool {
    /* [V68] Popups primero: selector emergente (`/modelo`, `/sesiones`) y
     * tarjeta de aprobación tienen prioridad sobre la entrada y la paleta. */
    if ui.selector.is_some() {
        return manejar_tecla_selector(ui, tx_entrada, k).await;
    }
    if ui.aprobacion.is_some() {
        return manejar_tecla_aprobacion(ui, tx_entrada, k).await;
    }
    if ui.paleta_abierta {
        return manejar_tecla_paleta(ui, tx_entrada, k).await;
    }
    match k.code {
        KeyCode::Enter => manejar_enter(ui, tx_entrada, k).await,
        /* [V63] `Tab` alterna el modo de sesión (Shift+Tab hacia atrás). */
        KeyCode::Tab => alternar_modo(ui, tx_entrada, true).await,
        KeyCode::BackTab => alternar_modo(ui, tx_entrada, false).await,
        KeyCode::Backspace => ui.retroceder(),
        KeyCode::Delete => ui.borrar_adelante(),
        KeyCode::Left => ui.cursor = ui.cursor.saturating_sub(1),
        KeyCode::Right => ui.cursor = (ui.cursor + 1).min(ui.entrada.chars().count()),
        KeyCode::Home => ui.cursor = inicio_de_linea(&ui.entrada, ui.cursor),
        KeyCode::End => ui.cursor = fin_de_linea(&ui.entrada, ui.cursor),
        KeyCode::Esc => {
            if ui.ocupado {
                let _ = tx_cancelar.try_send(());
                ui.estado = "cancelando el turno…".into();
                return true;
            }
            return false;
        }
        KeyCode::Up => subir(ui, historial, historial_idx),
        KeyCode::Down => bajar(ui, historial, historial_idx),
        KeyCode::PageUp => ui.scroll_arriba(ui.alto_visible.max(1)),
        KeyCode::PageDown => ui.scroll_abajo(ui.alto_visible.max(1)),
        // Ctrl+J (el `\n` que llega en modo raw) inserta un salto de línea.
        KeyCode::Char('j') if k.modifiers.contains(KeyModifiers::CONTROL) => ui.insertar('\n'),
        KeyCode::Char(c) if k.modifiers.contains(KeyModifiers::CONTROL) => {
            return manejar_ctrl(ui, c, k.modifiers.contains(KeyModifiers::ALT));
        }
        KeyCode::Char(c) => ui.insertar(c),
        _ => {}
    }
    true
}

/// [V63] `Tab` (y `Shift+Tab` hacia atrás) alterna el modo de sesión en el
/// ciclo `predeterminado → plan → autonomo`. La UI pinta el badge al instante
/// (cambio optimista) y manda `/modo <nuevo>` al worker, que lo aplica a los
/// turnos siguientes y confirma con `EventoTui::Modo`.
async fn alternar_modo(
    ui: &mut UiEstado,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    adelante: bool,
) {
    let siguiente = super::comandos::siguiente_modo(&ui.modo, adelante);
    ui.modo = siguiente.to_string();
    let _ = tx_entrada.send(format!("/modo {siguiente}")).await;
}

/// Enter: envía la entrada (si no está vacía) salvo que venga con Shift, Alt
/// o Ctrl, que insertan un salto de línea (entrada multilínea, como opencode).
async fn manejar_enter(
    ui: &mut UiEstado,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    k: crossterm::event::KeyEvent,
) {
    if k.modifiers
        .intersects(KeyModifiers::SHIFT | KeyModifiers::ALT | KeyModifiers::CONTROL)
    {
        ui.insertar('\n');
        return;
    }
    let texto = std::mem::take(&mut ui.entrada);
    ui.cursor = 0;
    if !texto.trim().is_empty() {
        let _ = tx_entrada.send(texto).await;
    }
}

/// ↑: mueve el cursor una fila visual arriba (o una línea envuelta); en la
/// primera fila pasa al historial. Si el historial está vacío, `get` devuelve
/// `None` y no ocurre nada.
fn subir(ui: &mut UiEstado, historial: &[String], historial_idx: &mut usize) {
    let ancho = ui.ancho_entrada.max(1);
    if let Some(nuevo) = mover_cursor_fila(&ui.entrada, ui.cursor, ancho, -1) {
        ui.cursor = nuevo;
        return;
    }
    *historial_idx = historial_idx.saturating_sub(1);
    if let Some(prev) = historial.get(*historial_idx) {
        ui.entrada = prev.clone();
        ui.cursor = ui.entrada.chars().count();
    }
}

/// ↓: mueve el cursor una fila visual abajo; en la última fila pasa al
/// historial.
fn bajar(ui: &mut UiEstado, historial: &[String], historial_idx: &mut usize) {
    let ancho = ui.ancho_entrada.max(1);
    if let Some(nuevo) = mover_cursor_fila(&ui.entrada, ui.cursor, ancho, 1) {
        ui.cursor = nuevo;
        return;
    }
    historial_abajo(ui, historial, historial_idx);
}

/// Atajos con `Ctrl` (y `Ctrl+Alt`): salir, paleta, inicio/final y scroll
/// fino. Devuelve `false` solo para `Ctrl+C`.
fn manejar_ctrl(ui: &mut UiEstado, c: char, alt: bool) -> bool {
    if c == 'c' {
        return false;
    }
    if c == 'p' {
        ui.abrir_paleta();
        return true;
    }
    /* [V71] Plegado visual: Ctrl+R razonamiento, Ctrl+D diffs, Ctrl+B panel. */
    if !alt {
        match c {
            'r' => {
                ui.alternar_razonamiento();
                return true;
            }
            'd' => {
                ui.alternar_diffs();
                return true;
            }
            'b' => {
                ui.alternar_panel();
                return true;
            }
            _ => {}
        }
    }
    if c == 'g' {
        if alt {
            ui.scroll_final();
        } else {
            ui.scroll_inicio();
        }
        return true;
    }
    if alt {
        match c {
            'u' => ui.scroll_arriba((ui.alto_visible / 2).max(1)),
            'd' => ui.scroll_abajo((ui.alto_visible / 2).max(1)),
            'y' => ui.scroll_arriba(1),
            'e' => ui.scroll_abajo(1),
            _ => {}
        }
    }
    true
}

/// Teclas con la paleta de comandos abierta: navegación, ejecución y cierre.
async fn manejar_tecla_paleta(
    ui: &mut UiEstado,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    k: crossterm::event::KeyEvent,
) -> bool {
    match k.code {
        KeyCode::Esc => ui.cerrar_paleta(),
        KeyCode::Up => ui.paleta_arriba(),
        KeyCode::Down => ui.paleta_abajo(),
        KeyCode::Enter => {
            if let Some(cmd) = ui.comando_paleta_actual() {
                ui.cerrar_paleta();
                let _ = tx_entrada.send(cmd.to_string()).await;
            }
        }
        KeyCode::Char('p') if k.modifiers.contains(KeyModifiers::CONTROL) => ui.cerrar_paleta(),
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return false,
        _ => {}
    }
    true
}

/// [V68] Teclas con un selector emergente abierto (`/modelo`, `/sesiones`):
/// `↑↓` mueven, `Enter` reenvía el comando de la opción activa y `Esc` cierra
/// sin ejecutar nada. `Ctrl+C` sale.
async fn manejar_tecla_selector(
    ui: &mut UiEstado,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    k: crossterm::event::KeyEvent,
) -> bool {
    match k.code {
        KeyCode::Esc => ui.cerrar_selector(),
        KeyCode::Up => ui.selector_arriba(),
        KeyCode::Down => ui.selector_abajo(),
        KeyCode::Enter => {
            if let Some(cmd) = ui.comando_selector_actual() {
                ui.cerrar_selector();
                let _ = tx_entrada.send(cmd).await;
            }
        }
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return false,
        _ => {}
    }
    true
}

/// [V68] Teclas con la tarjeta de aprobación visible: `y` permite una vez,
/// `a` permite siempre en la sesión, `n` rechaza y `Esc` cancela la espera
/// (la petición sigue pendiente). Otras teclas se ignoran.
async fn manejar_tecla_aprobacion(
    ui: &mut UiEstado,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    k: crossterm::event::KeyEvent,
) -> bool {
    let decision = match k.code {
        KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return false,
        KeyCode::Esc => super::gate::CANCELAR_APROBACION,
        KeyCode::Char('y') | KeyCode::Char('Y') => "y",
        KeyCode::Char('a') | KeyCode::Char('A') => "siempre",
        KeyCode::Char('n') | KeyCode::Char('N') => "n",
        _ => return true,
    };
    ui.aprobacion = None;
    if decision == super::gate::CANCELAR_APROBACION {
        ui.estado = "aprobación cancelada — la petición sigue pendiente".to_string();
    }
    let _ = tx_entrada.send(decision.to_string()).await;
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
