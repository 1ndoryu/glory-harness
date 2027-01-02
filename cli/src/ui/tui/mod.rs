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
    historial_desde_persistencia, procesar_turno_cancelable_con_modo, TurnoResultado, UsoTurno,
};
pub(crate) use crate::ui::exportar::{guardar_export, render_markdown, ItemExport};

mod bloques;
mod bucle;
mod cabecera;
mod comandos;
mod detalle;
mod entrada;
mod estado;
mod gate;
mod paleta;
mod panel;
mod popups;
mod render;
mod selector;
mod teclado;
mod texto;
mod worker;
pub use bucle::tui;
pub(crate) use detalle::DetalleNivel;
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
    /// [V109] Argumentos con que se llamó a la tool (`ToolStart`): los pintan
    /// los niveles de detalle `intermedio` y `completo`.
    argumentos: Option<serde_json::Value>,
    /// [V109] Salida recortada de la tool (`ToolResult.salida`) para el
    /// detalle desplegado.
    salida: Option<String>,
}

/// [V68] Opción de un selector emergente (`/modelo`, `/sesiones`): la UI la
/// pinta y, al elegirla, reenvía `comando` al worker como si se hubiera
/// tecleado (mismo camino que la paleta).
#[derive(Debug, Clone)]
struct OpcionSelector {
    etiqueta: String,
    detalle: String,
    comando: String,
}

/// [V68] Selector emergente dirigido por el worker: `↑↓` mueven, `Enter`
/// envía el comando de la opción activa, `Esc` cierra sin ejecutar.
#[derive(Debug)]
struct SelectorTui {
    titulo: String,
    opciones: Vec<OpcionSelector>,
    idx: usize,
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
    /// [V71] `ruta` es el archivo que toca la tool (si lo trae) para el
    /// panel lateral de archivos tocados.
    ToolInicio {
        tool: String,
        ruta: Option<String>,
        /// [V109] Argumentos de la llamada para el detalle de la tool.
        argumentos: Option<serde_json::Value>,
    },
    /// [V71] Pensamiento completo del modelo (`AgenteEvento::Razonamiento`)
    /// para el bloque plegable del asistente (`Ctrl+R`).
    RazonamientoTexto(String),
    /// Tool terminada (ok o error).
    ToolFin {
        tool: String,
        ok: bool,
        resumen: Option<String>,
        diff: Option<String>,
        /// [V109] Salida recortada de la tool para el detalle desplegado.
        salida: Option<String>,
    },
    /// Error del turno o del historial.
    Error(String),
    /// Estado/aviso transitorio (barra inferior).
    Estado(String),
    /// Tokens de una llamada al LLM (prompt, completion) para el pie de uso.
    Uso(u32, u32),
    /// Tokens de prompt servidos desde la caché del proveedor en una llamada.
    UsoCache(u32),
    /// [V63] Modo de sesión vigente (`plan`/`predeterminado`/`autonomo`): lo
    /// confirma el worker tras `/modo` o `Tab`; la cabecera pinta el badge.
    Modo(String),
    /// [V63] Ocupación de la ventana de contexto (%) del último desglose
    /// (`AgenteEvento::ContextoDetalle`), para el indicador `ctx N%`.
    Contexto(f32),
    /// Aviso del sistema que se añade como bloque a la conversación.
    Aviso(String),
    /// `/nuevo`: vacía la conversación visible y vuelve al final.
    NuevaConversacion,
    /// [V68] Abre un selector emergente (`/modelo`, `/sesiones`).
    Selector(SelectorTui),
    /// [V68] Petición de aprobación pendiente: la UI pinta la tarjeta
    /// interactiva (`y` una vez, `a` sesión, `n` rechazar, `Esc` cancelar).
    Aprobacion(glory_harness_core::aprobacion::PeticionAprobacion),
    /// [V68] `/sesiones <id>`: sustituye la conversación visible por la
    /// cargada de SQLite.
    CargarConversacion(Vec<Bloque>),
    /// [V68] `/modelo`: proveedor y modelo elegidos (cabecera).
    Modelo(String, String),
    /// [V68] `/modelo … razonamiento`: nivel elegido (`None` = default).
    Razonamiento(Option<String>),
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
    /// [V71] Pensamiento completo del modelo (bloque plegable, Ctrl+R).
    razonamiento: String,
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
    /// [V75] Sugerencia `/` seleccionada en la entrada y si el usuario las
    /// ocultó con `Esc` (se reactivan al editar el texto).
    sugerencia_idx: usize,
    sugerencias_ocultas: bool,
    /// [V63] Modo de sesión visible (badge de la cabecera y color del prompt):
    /// `predeterminado` | `plan` | `autonomo`. `Tab` y `/modo` lo cambian.
    modo: String,
    /// [V63] Rama git del workspace (si es repo), fija durante la sesión.
    git: Option<String>,
    /// [V63] Ocupación de la ventana de contexto (%) que reporta el runtime
    /// en cada llamada (`DesgloseContexto`); `None` hasta la primera.
    contexto_pct: Option<f32>,
    /// [V68] Selector emergente abierto (`/modelo`, `/sesiones`); tiene
    /// prioridad de teclado sobre la entrada y la paleta.
    selector: Option<SelectorTui>,
    /// [V68] Tarjeta de aprobación visible: la UI espera `y`/`a`/`n`/`Esc`
    /// mientras el gate del worker está bloqueado en `rx_entrada`.
    aprobacion: Option<glory_harness_core::aprobacion::PeticionAprobacion>,
    /// [V68] `proveedor/modelo` aplicado por `/modelo`: la cabecera sustituye
    /// el prefijo `modelo` de la cabecera base.
    modelo: Option<String>,
    /// [V68] Nivel de razonamiento aplicado por `/modelo` (`rz:n` en la
    /// cabecera); `None` = default del proveedor.
    razonamiento: Option<String>,
    /// [V71] ¿Razonamiento desplegado en los bloques del asistente? (Ctrl+R)
    razonamiento_visible: bool,
    /// [V71] ¿Diffs desplegados bajo cada tool? (Ctrl+D)
    diffs_visibles: bool,
    /// [V109] Nivel de detalle de las tools (`/detalle`, `Ctrl+E`): compacto,
    /// intermedio o completo; se persiste junto al tema.
    detalle: DetalleNivel,
    /// [V71] Panel lateral derecho con contexto, uso y archivos tocados
    /// (Ctrl+B); solo se pinta con 120 columnas o más.
    panel_lateral: bool,
    /// [V75] Pestaña activa del panel lateral (`Resumen`/`Archivos`/`Tools`).
    panel_tab: usize,
    /// [V71] Ruta del workspace para la bienvenida y el panel lateral.
    workspace: Option<String>,
    /// [V71] Archivos tocados por las tools en la sesión (panel lateral).
    archivos: Vec<String>,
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
    /// [V71] Plegado con el que se generaron las filas (Ctrl+R / Ctrl+D).
    razonamiento_visible: bool,
    diffs_visibles: bool,
    /// [V109] Nivel de detalle con el que se generaron las filas (`Ctrl+E`).
    detalle: DetalleNivel,
}


#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_detalle;
