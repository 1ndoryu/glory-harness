//! TUI enriquecida (Fase 5, opción B sobre el híbrido C): `glory-harness chat
//! --tui`. Interfaz tipo opencode-ligero con ratatui+crossterm, sobre el MISMO
//! contrato `AgenteEvento` y el mismo `procesar_turno` que el REPL lineal
//! (`chat.rs`): solo cambia la capa de presentación, no el flujo.
//!
//! Modelo visual (inspirado en opencode/claude-code, simplificado para una
//! sola conversación):
//!   - cabecera (1 fila): `gh` + modelo/workspace + indicador de actividad;
//!   - mensajes: un bloque por turno (cabecera `tú`/`asistente` + cuerpo con
//!     markdown ligero + tools inline dim);
//!   - streaming en vivo: los `Token` se acumulan en el bloque actual y se
//!     repintan a ~20 fps (la v1 solo mostraba "pensando…" y volcaba la
//!     respuesta entera al final);
//!   - barra de estado (1 fila) bajo el prompt con el estado transitorio o la
//!     ayuda de teclas;
//!   - prompt inferior con borde: `> ` + entrada, cursor seguro con acentos
//!     (la v1 usaba índices de bytes → panic UTF-8 al escribir en español) y
//!     auto-desplazamiento horizontal cuando el texto supera el ancho.
//!
//! Scroll: el texto se pre-envuelve en filas visuales exactas (`envolver_*`)
//! antes de pasarlo a ratatui, así el número de filas reales se conoce sin
//! depender de APIs privadas de ratatui 0.29 (`line_count`/`WordWrapper` son
//! `mod` internos). El auto-scroll muestra siempre el final; PgUp/PgDn o la
//! rueda del ratón desplazan manualmente.
//!
//! El bucle de UI es un único hilo: drena los eventos del worker del turno
//! (`try_recv`), lee teclado con `poll(50ms)` y redibuja. El worker (tokio)
//! ejecuta `procesar_turno` y publica eventos tipados (`EventoTui`) por un
//! canal **sin límite** — `send` es síncrono y nunca bloquea ni paniquea con
//! "Cannot block the current thread from within a runtime" (bug real visto
//! 02-09-2026), y los tokens no se pierden si la UI va lenta.

pub(crate) use std::io;
pub(crate) use std::sync::Arc;
pub(crate) use std::time::Duration;

pub(crate) use crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
    Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind,
};
pub(crate) use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
pub(crate) use ratatui::backend::CrosstermBackend;
pub(crate) use ratatui::layout::{Constraint, Direction, Layout, Rect};
pub(crate) use ratatui::style::{Color, Modifier, Style};
pub(crate) use ratatui::text::{Line, Span};
pub(crate) use ratatui::widgets::{Block, Borders, Clear, Paragraph};
pub(crate) use ratatui::{Frame, Terminal};
pub(crate) use unicode_width::UnicodeWidthStr;
pub(crate) use uuid::Uuid;

pub(crate) use glory_harness_core::evento::AgenteEvento;
pub(crate) use glory_harness_core::runtime::AgentRuntime;

pub(crate) use crate::run::{construir_harness_durable, workspace_de_opciones, HarnessCli, OpcionesRun};
pub(crate) use crate::turno::{
    historial_desde_persistencia, procesar_turno_cancelable, TurnoResultado, UsoTurno,
};
pub(crate) use crate::ui::exportar::{guardar_export, render_markdown, ItemExport};

mod bloques;
mod bucle;
mod entrada;
mod teclado;
mod gate;
mod paleta;
mod render;
mod texto;
mod worker;
pub use bucle::tui;
use texto::byte_index;

/* [318A-17 B3-F5] Helpers de transcripción para `/export`: mantienen el
 * bucle worker corto (el cuerpo de `spawn_worker` ya está al límite). */

/// Anota el mensaje de usuario solo si es nuevo (los reenvíos tras aprobar
/// repiten el mismo texto y no deben duplicar la transcripción).
fn anotar_usuario(transcripcion: &mut Vec<ItemExport>, texto: &str, es_reenvio: bool) {
    if !es_reenvio {
        transcripcion.push(ItemExport::usuario(texto.to_string()));
    }
}

/// Anota la respuesta del asistente con sus tools; se omite solo si no hubo
/// ni texto ni herramientas (p. ej. turnos sin contenido).
fn anotar_asistente(transcripcion: &mut Vec<ItemExport>, respuesta: &TurnoResultado) {
    if !respuesta.texto.is_empty() || !respuesta.herramientas.is_empty() {
        transcripcion.push(ItemExport::asistente(
            respuesta.texto.clone(),
            respuesta.herramientas.clone(),
        ));
    }
}

/// [318A-17 B3-F5] `/export [archivo]` en la TUI: escribe el Markdown a
/// archivo (ruta dada o nombre por defecto `export-<fecha>.md`) y avisa por
/// `EventoTui::Estado`/`Error`. La TUI no vuelca a consola (pantalla raw).
fn exportar_en_tui(
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    transcripcion: &[ItemExport],
    conversacion_id: Uuid,
    ruta: Option<&str>,
) {
    let markdown = render_markdown(conversacion_id, transcripcion, chrono::Utc::now());
    let destino = match ruta {
        Some(ruta) if !ruta.trim().is_empty() => ruta.trim().to_string(),
        _ => crate::ui::exportar::ruta_predeterminada(),
    };
    match guardar_export(&destino, &markdown) {
        Ok(()) => {
            let _ = tx_eventos.send(EventoTui::Estado(format!(
                "conversación exportada a {destino}"
            )));
        }
        Err(e) => {
            let _ = tx_eventos.send(EventoTui::Error(e));
        }
    }
}

/// Rol de un bloque del historial visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rol {
    Usuario,
    Asistente,
    /// Aviso del sistema (p. ej. `/ayuda`): bloque informativo sin turno.
    Aviso,
    /// Error del turno o del historial: bloque en rojo dentro de la
    /// conversación (antes solo cabía una línea truncada en la barra).
    Error,
}

/// Estado de una tool inline en el bloque del asistente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolEstado {
    EnCurso,
    Ok,
    Error,
}

/// Línea de tool del bloque del asistente (visible inline, estilo opencode).
#[derive(Debug)]
struct ToolLinea {
    tool: String,
    estado: ToolEstado,
    resumen: Option<String>,
    diff: Option<String>,
}

/// Eventos del worker del turno hacia la UI. Canal sin límite.
enum EventoTui {
    /// Eco del texto que el usuario envió (se pinta como bloque del usuario).
    MensajeUsuario(String),
    /// El asistente empezó a responder: empieza el bloque del asistente.
    EmpiezaTurno,
    /// Fragmento de texto generado por el LLM (streaming en vivo).
    Token(String),
    /// Tool en curso (se muestra inline en el bloque del asistente).
    ToolInicio { tool: String },
    /// Tool terminada (ok o error).
    ToolFin {
        tool: String,
        ok: bool,
        resumen: Option<String>,
        diff: Option<String>,
    },
    /// Error del turno o del historial.
    Error(String),
    /// Estado/aviso transitorio (barra inferior).
    Estado(String),
    /// Tokens de una llamada al LLM (prompt, completion) para el pie de uso.
    Uso(u32, u32),
    /// Tokens de prompt servidos desde la caché del proveedor en una llamada.
    UsoCache(u32),
    /// Aviso del sistema que se añade como bloque a la conversación.
    Aviso(String),
    /// `/nuevo`: vacía la conversación visible y vuelve al final.
    NuevaConversacion,
    /// El turno terminó (cierra el bloque del asistente y libera el estado).
    FinTurno,
    /// El worker terminó la sesión (comando `/salir` o canal cerrado).
    Fin,
}

/// Un bloque de mensaje (turno de usuario o de asistente) con su rol.
#[derive(Debug)]
struct Bloque {
    rol: Rol,
    /// Texto completo del bloque (los tokens se acumulan aquí durante el
    /// streaming; se parte por líneas lógicas y se envuelve al renderizar).
    cuerpo: String,
    /// Tools ejecutadas dentro del bloque del asistente.
    tools: Vec<ToolLinea>,
}

/// Estado visible de la TUI: bloques de mensaje, entrada, cursor, scroll.
#[derive(Debug)]
struct UiEstado {
    mensajes: Vec<Bloque>,
    /// Entrada actual del usuario (búfer editable multilínea: `\n` separa
    /// líneas; Shift+Enter/Ctrl+J insertan un salto y Enter envía).
    entrada: String,
    /// Cursor de edición en **índice de caracteres** (no de bytes): con
    /// `byte_index` nunca paniqueamos por UTF-8 (bug real 02-09-2026: se usaba
    /// un índice de bytes incrementado por carácter).
    cursor: usize,
    /// Estado/aviso transitorio que se pinta en la barra inferior.
    estado: String,
    /// Uso acumulado de la sesión (tokens y llamadas al LLM).
    uso: UsoTurno,
    /// ¿El asistente está respondiendo ahora mismo? (cabecera + borde prompt).
    ocupado: bool,
    salir: bool,
    /// ¿Seguimos el final del chat? Se desactiva al hacer scroll hacia arriba.
    siguiendo_final: bool,
    /// Desplazamiento manual en filas (válido solo si `!siguiendo_final`).
    scroll_manual: u16,
    /// Último `max_scroll` calculado al renderizar (filas totales − alto de la
    /// ventana). Lo usan PgUp/PgDn y la rueda para desplazarse desde el final
    /// sin saltar al inicio.
    max_scroll: u16,
    /// Alto de la ventana de mensajes en el último render (para PgUp/PgDn y
    /// media página proporcionales).
    alto_visible: u16,
    /// Ancho útil del prompt en el último render (para mover el cursor entre
    /// filas visuales con ↑↓). Se fija en `pintar_prompt`.
    ancho_entrada: usize,
    /// Paleta de comandos (`Ctrl+P`): abierta y elemento seleccionado.
    paleta_abierta: bool,
    paleta_idx: usize,
    /// Caché de filas pre-envueltas de los bloques **cerrados** (inmutables).
    /// [059A-S6] `a_lineas` re-envolvía TODO el historial en cada frame (~20
    /// fps): 4,8 ms/frame en release con 1.440 filas y creciendo lineal con la
    /// conversación. Ahora solo se re-envuelve la cola abierta (el bloque del
    /// asistente en streaming crece token a token); el prefijo cerrado se
    /// reutiliza mientras el ancho y el nº de bloques cerrados no cambien.
    cache_filas: CacheFilas,
}

/// Caché de `a_lineas`: filas visuales ya envueltas del prefijo de bloques
/// cerrados, para un ancho concreto. Los bloques cerrados nunca mutan (todo
/// cambio ocurre en el último bloque mientras está abierto o al hacer push de
/// uno nuevo), así que el prefijo es reutilizable entre frames.
#[derive(Debug)]
struct CacheFilas {
    /// Ancho con el que se envolvieron las filas (cambia en resize).
    ancho: usize,
    /// Cuántos bloques del prefijo cubren las filas.
    incluidos: usize,
    filas: Vec<Line<'static>>,
}

impl UiEstado {
    fn nuevo() -> Self {
        Self {
            mensajes: Vec::new(),
            entrada: String::new(),
            cursor: 0,
            estado: String::new(),
            uso: UsoTurno::default(),
            ocupado: false,
            salir: false,
            siguiendo_final: true,
            scroll_manual: 0,
            max_scroll: 0,
            alto_visible: 0,
            ancho_entrada: 80,
            paleta_abierta: false,
            paleta_idx: 0,
            cache_filas: CacheFilas {
                ancho: 0,
                incluidos: 0,
                filas: Vec::new(),
            },
        }
    }

    /// Inserta un carácter en la posición del cursor (índice de chars).
    fn insertar(&mut self, c: char) {
        let idx = byte_index(&self.entrada, self.cursor);
        self.entrada.insert(idx, c);
        self.cursor += 1;
    }

    /// Borra el carácter anterior al cursor (índice de chars).
    fn retroceder(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            let idx = byte_index(&self.entrada, self.cursor);
            self.entrada.remove(idx);
        }
    }

    /// Borra el carácter en la posición del cursor (tecla Delete).
    fn borrar_adelante(&mut self) {
        if self.cursor < self.entrada.chars().count() {
            let idx = byte_index(&self.entrada, self.cursor);
            self.entrada.remove(idx);
        }
    }

    /// Pega texto en la entrada (bracketed paste): normaliza los saltos a
    /// `\n`, cambia tabuladores por espacio y conserva los saltos (la entrada
    /// es multilínea) insertando en la posición del cursor.
    fn pegar(&mut self, texto: &str) {
        let normalizado = texto.replace("\r\n", "\n").replace('\r', "\n");
        let limpio: String = normalizado
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        if limpio.is_empty() {
            return;
        }
        let idx = byte_index(&self.entrada, self.cursor);
        self.entrada.insert_str(idx, &limpio);
        self.cursor += limpio.chars().count();
    }

    /// Empieza el bloque del usuario con el texto enviado.
    fn push_usuario(&mut self, texto: String) {
        self.mensajes.push(Bloque {
            rol: Rol::Usuario,
            cuerpo: texto,
            tools: Vec::new(),
        });
    }

    /// `/nuevo`: vacía la conversación visible (mensajes y caché de filas) y
    /// vuelve a seguir el final; el historial de entrada (↑↓) se conserva.
    fn reiniciar_conversacion(&mut self) {
        self.mensajes.clear();
        self.cache_filas = CacheFilas {
            ancho: 0,
            incluidos: 0,
            filas: Vec::new(),
        };
        self.siguiendo_final = true;
        self.scroll_manual = 0;
        self.max_scroll = 0;
    }

    /// Añade un aviso del sistema (p. ej. `/ayuda`) como bloque del historial.
    fn push_aviso(&mut self, texto: String) {
        self.mensajes.push(Bloque {
            rol: Rol::Aviso,
            cuerpo: texto,
            tools: Vec::new(),
        });
    }

    /// Añade un error como bloque de la conversación. Si el último bloque es
    /// un asistente vacío (el turno falló antes de responder), lo quita para
    /// no dejar una cabecera `asistente ·` huérfana.
    fn push_error(&mut self, texto: String) {
        if let Some(ultimo) = self.mensajes.last() {
            if ultimo.rol == Rol::Asistente && ultimo.cuerpo.is_empty() && ultimo.tools.is_empty()
            {
                self.mensajes.pop();
            }
        }
        self.mensajes.push(Bloque {
            rol: Rol::Error,
            cuerpo: texto,
            tools: Vec::new(),
        });
        self.estado.clear();
    }

    /// Empieza el bloque del asistente (vacío hasta que llegan tokens/tools).
    fn push_asistente(&mut self) {
        self.mensajes.push(Bloque {
            rol: Rol::Asistente,
            cuerpo: String::new(),
            tools: Vec::new(),
        });
    }

    /// Añade un fragmento de texto al cuerpo del bloque del asistente en curso.
    fn push_token(&mut self, token: &str) {
        if let Some(ultimo) = self.mensajes.last_mut() {
            if ultimo.rol == Rol::Asistente {
                ultimo.cuerpo.push_str(token);
                return;
            }
        }
        // Sin bloque de asistente (caso raro): crea uno.
        self.mensajes.push(Bloque {
            rol: Rol::Asistente,
            cuerpo: token.to_string(),
            tools: Vec::new(),
        });
    }

    /// Marca la tool como en curso (la añade al bloque del asistente actual).
    fn tool_inicio(&mut self, tool: String) {
        // Garantiza un bloque de asistente en curso y toma su referencia sin
        // `.unwrap()` (si acabamos de crearlo, `last_mut` siempre es `Some`).
        if !matches!(self.mensajes.last(), Some(b) if b.rol == Rol::Asistente) {
            self.mensajes.push(Bloque {
                rol: Rol::Asistente,
                cuerpo: String::new(),
                tools: Vec::new(),
            });
        }
        let bloque = match self.mensajes.last_mut() {
            Some(b) if b.rol == Rol::Asistente => b,
            // Caso imposible tras el push anterior; si llegara, no añade tool.
            _ => return,
        };
        let ya_activa = bloque
            .tools
            .iter()
            .any(|t| t.tool == tool && t.estado == ToolEstado::EnCurso);
        if !ya_activa {
            bloque.tools.push(ToolLinea {
                tool,
                estado: ToolEstado::EnCurso,
                resumen: None,
                diff: None,
            });
        }
    }

    /// Cierra la última tool en curso con el mismo nombre (ok/error) y su
    /// resumen/diff si los trajo el evento.
    fn tool_fin(&mut self, tool: &str, ok: bool, resumen: Option<String>, diff: Option<String>) {
        let bloque = match self.mensajes.last_mut() {
            Some(b) if b.rol == Rol::Asistente => b,
            _ => return,
        };
        if let Some(t) = bloque
            .tools
            .iter_mut()
            .rev()
            .find(|t| t.tool == tool && t.estado == ToolEstado::EnCurso)
        {
            t.estado = if ok {
                ToolEstado::Ok
            } else {
                ToolEstado::Error
            };
            t.resumen = resumen;
            t.diff = diff;
        } else if !ok {
            // Error sin ToolStart previo: se muestra igualmente.
            bloque.tools.push(ToolLinea {
                tool: tool.to_string(),
                estado: ToolEstado::Error,
                resumen,
                diff,
            });
        }
    }

    /// Sube `paso` filas el historial (hacia el inicio). Si veníamos siguiendo
    /// el final, parte de `max_scroll` para no saltar al principio.
    fn scroll_arriba(&mut self, paso: u16) {
        let base = if self.siguiendo_final {
            self.max_scroll
        } else {
            self.scroll_manual
        };
        self.scroll_manual = base.saturating_sub(paso);
        self.siguiendo_final = false;
    }

    /// Baja `paso` filas el historial (hacia el final). Al alcanzar
    /// `max_scroll` vuelve a seguir el final automáticamente.
    fn scroll_abajo(&mut self, paso: u16) {
        if self.siguiendo_final {
            return;
        }
        let nuevo = self.scroll_manual.saturating_add(paso);
        if nuevo >= self.max_scroll {
            self.scroll_manual = self.max_scroll;
            self.siguiendo_final = true;
        } else {
            self.scroll_manual = nuevo;
        }
    }

    /// `Ctrl+G`: ir al inicio del historial.
    fn scroll_inicio(&mut self) {
        self.scroll_manual = 0;
        self.siguiendo_final = false;
    }

    /// `Ctrl+Alt+G`: volver al final y seguir el streaming.
    fn scroll_final(&mut self) {
        self.scroll_manual = self.max_scroll;
        self.siguiendo_final = true;
    }

    /// Abre la paleta de comandos con el primer elemento seleccionado.
    fn abrir_paleta(&mut self) {
        self.paleta_abierta = true;
        self.paleta_idx = 0;
    }

    /// Cierra la paleta sin ejecutar nada.
    fn cerrar_paleta(&mut self) {
        self.paleta_abierta = false;
    }

    /// Mueve la selección de la paleta una posición hacia arriba.
    fn paleta_arriba(&mut self) {
        self.paleta_idx = self.paleta_idx.saturating_sub(1);
    }

    /// Mueve la selección de la paleta una posición hacia abajo.
    fn paleta_abajo(&mut self) {
        let ultimo = paleta::COMANDOS_PALETA.len().saturating_sub(1);
        self.paleta_idx = (self.paleta_idx + 1).min(ultimo);
    }

    /// Comando slash seleccionado en la paleta.
    fn comando_paleta_actual(&self) -> Option<&'static str> {
        paleta::COMANDOS_PALETA
            .get(self.paleta_idx)
            .map(|c| c.comando)
    }
}

#[cfg(test)]
mod pruebas;
