//! [V63] Comandos `/` de modo, plan y `/undo` de la TUI: `/modo` (y `Tab`),
//! `/plan [aprobar|descartar]` y `/undo` sobre el historial de checkpoints de
//! la sesión. Viven aparte de `worker.rs` para mantener ambos bajo el tope de
//! líneas efectivas; la maquinaria es la misma del REPL (`ui/plan.rs` y
//! `glory_harness_core::plan`), sin pregunta interactiva en pantalla raw.

use super::*;

use glory_harness_core::historial::{historial_compartido, HistorialCompartido};
use glory_harness_core::sandbox::SandboxArchivos;

/// Estado de la sesión de la TUI que los comandos `/` pueden mutar.
pub(crate) struct SesionTui {
    pub conversacion_id: Uuid,
    /// Transcripción de la sesión para `/export`.
    pub transcripcion: Vec<ItemExport>,
    /// Modo vigente de la sesión: se pasa en cada turno como `modo_forzado`.
    pub modo: String,
    /// Checkpoints de la sesión para `/undo` (mismo store que el REPL).
    pub historial: HistorialCompartido,
    /// [V68] `/modelo` cambió proveedor/modelo/razonamiento: el worker
    /// descarta el harness perezoso y lo reconstruye con las opciones nuevas.
    pub reconstruir_harness: bool,
}

impl SesionTui {
    pub(crate) fn nueva(modo: String) -> Self {
        Self {
            conversacion_id: Uuid::new_v4(),
            transcripcion: Vec::new(),
            modo,
            historial: historial_compartido(),
            reconstruir_harness: false,
        }
    }
}

/// Contexto de un comando `/` de la TUI: canal de eventos, sesión, comandos
/// personalizados del workspace, harness (si ya se construyó) y opciones.
pub(crate) struct CtxComando<'a> {
    pub tx: &'a tokio::sync::mpsc::UnboundedSender<EventoTui>,
    pub sesion: &'a mut SesionTui,
    pub comandos: &'a [glory_harness_core::skill::ComandoSlash],
    pub workspace: &'a Option<std::path::PathBuf>,
    pub harness: Option<&'a HarnessCli>,
    pub opciones: &'a mut OpcionesRun,
}

/// Siguiente modo del ciclo de `Tab`: `predeterminado → plan → autonomo` (y
/// al revés con `Shift+Tab`). Un modo desconocido (p. ej. `meta` de `--modo`)
/// arranca el ciclo por el extremo correspondiente.
pub(crate) fn siguiente_modo(actual: &str, adelante: bool) -> &'static str {
    let n = paleta::MODOS_TUI.len();
    let idx = match (paleta::MODOS_TUI.iter().position(|m| *m == actual), adelante) {
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
        (None, true) => 0,
        (None, false) => n - 1,
    };
    paleta::MODOS_TUI[idx]
}

/// `true` si `modo` es uno de los modos que acepta `/modo` en la TUI.
pub(crate) fn modo_valido(modo: &str) -> bool {
    paleta::MODOS_TUI.contains(&modo)
}

/// `/modo [plan|predeterminado|autonomo]`: sin argumento muestra el modo
/// vigente y las opciones; con argumento lo cambia en la sesión (badge en la
/// cabecera + aviso transitorio en la barra). El cambio se aplica al turno
/// siguiente: el worker pasa el modo vigente en cada turno.
pub(crate) fn comando_modo(
    argumento: Option<&str>,
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &mut SesionTui,
    opciones: &mut OpcionesRun,
) {
    let Some(nuevo) = argumento.map(str::trim).filter(|a| !a.is_empty()) else {
        let _ = tx.send(EventoTui::Aviso(format!(
            "modo actual: {} ({})\nopciones: {} · Tab alterna",
            sesion.modo,
            paleta::descripcion_modo(&sesion.modo),
            paleta::MODOS_TUI.join(" · "),
        )));
        return;
    };
    if !modo_valido(nuevo) {
        let _ = tx.send(EventoTui::Estado(format!(
            "✗ modo desconocido: {nuevo} (usa {})",
            paleta::MODOS_TUI.join("|")
        )));
        /* Reafirma el modo vigente: deshace el cambio optimista de `Tab`. */
        let _ = tx.send(EventoTui::Modo(sesion.modo.clone()));
        return;
    }
    sesion.modo = nuevo.to_string();
    /* Si el harness aún no existe, se construirá con este modo. */
    opciones.modo = Some(nuevo.to_string());
    let _ = tx.send(EventoTui::Modo(nuevo.to_string()));
    let _ = tx.send(EventoTui::Estado(format!(
        "modo: {nuevo} — {}",
        paleta::descripcion_modo(nuevo)
    )));
}

/// `/plan` y `/plan estado`: muestra la propuesta acumulada del modo plan.
pub(crate) fn comando_plan_ver(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    harness: Option<&HarnessCli>,
) {
    let Some(plan) = harness.and_then(|h| h.runtime.plan_actual()) else {
        let _ = tx.send(EventoTui::Aviso(
            "no hay propuesta de plan (activa el modo plan con /modo plan o Tab)".into(),
        ));
        return;
    };
    let _ = tx.send(EventoTui::Aviso(aviso_plan(&plan)));
}

/// `/plan aprobar`: aplica la propuesta acumulada dejando checkpoint para
/// `/undo` (misma maquinaria que el REPL, sin pregunta interactiva).
pub(crate) fn comando_plan_aprobar(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    harness: Option<&HarnessCli>,
    sesion: &mut SesionTui,
    workspace: &Option<std::path::PathBuf>,
) {
    let Some(plan) = harness.and_then(|h| h.runtime.plan_actual()) else {
        let _ = tx.send(EventoTui::Aviso(
            "no hay propuesta de plan (activa el modo plan con /modo plan o Tab)".into(),
        ));
        return;
    };
    if !glory_harness_core::plan::tiene_cambios(&plan) {
        let _ = tx.send(EventoTui::Aviso(
            "no hay cambios propuestos que aplicar".into(),
        ));
        return;
    }
    let sandbox = match workspace.as_deref().map(SandboxArchivos::nuevo).transpose() {
        Ok(Some(sandbox)) => sandbox,
        Ok(None) => {
            let _ = tx.send(EventoTui::Error(
                "sin workspace: no se puede aplicar la propuesta".into(),
            ));
            return;
        }
        Err(e) => {
            let _ = tx.send(EventoTui::Error(format!("sandbox inválido: {e}")));
            return;
        }
    };
    match glory_harness_core::plan::aplicar_plan_con_checkpoint(
        &plan,
        &sandbox,
        &sesion.historial,
    ) {
        Ok(msg) => {
            let _ = tx.send(EventoTui::Aviso(format!(
                "[plan] {msg}\n/undo revierte este cambio (checkpoint de la sesión)"
            )));
        }
        Err(e) => {
            let _ = tx.send(EventoTui::Error(format!(
                "no se pudo aplicar la propuesta: {e}"
            )));
        }
    }
}

/// `/plan descartar`: descarta la propuesta sin aplicar nada.
pub(crate) fn comando_plan_descartar(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    harness: Option<&HarnessCli>,
) {
    match harness.and_then(|h| h.runtime.plan_actual()) {
        Some(plan) => {
            let _ = tx.send(EventoTui::Aviso(
                glory_harness_core::plan::descartar_plan(&plan),
            ));
        }
        None => {
            let _ = tx.send(EventoTui::Aviso(
                "no hay propuesta de plan que descartar".into(),
            ));
        }
    }
}

/// `/undo`: revierte el último checkpoint de la sesión (plan aprobado).
pub(crate) fn comando_undo(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &SesionTui,
    workspace: &Option<std::path::PathBuf>,
) {
    match crate::ui::plan::ejecutar_undo(&sesion.historial, workspace) {
        Ok(msg) => {
            let _ = tx.send(EventoTui::Aviso(msg));
        }
        Err(e) => {
            let _ = tx.send(EventoTui::Error(e));
        }
    }
}

/// [V63] Texto del aviso de propuesta: resumen del diff acumulado y la pista
/// de los comandos que la resuelven.
fn aviso_plan(plan: &glory_harness_core::plan::PlanCompartida) -> String {
    format!(
        "{}\n/plan aprobar para aplicar · /plan descartar para descartar",
        glory_harness_core::plan::resumen_plan(plan)
    )
}

/// [V63] Tras un turno en modo plan con cambios acumulados, anuncia la
/// propuesta en la conversación para que el usuario la apruebe o descarte.
pub(crate) fn anunciar_plan(
    runtime: &AgentRuntime,
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) {
    if let Some(plan) = runtime.plan_actual() {
        if glory_harness_core::plan::tiene_cambios(&plan) {
            let _ = tx.send(EventoTui::Aviso(aviso_plan(&plan)));
        }
    }
}
