//! Pruebas de `comandos::run`: ventana inyectada y `--razonamiento` llegan al
//! `TurnoConfig` del runtime antes de construir (movidas de `run.rs` para no
//! pasar de 450 líneas efectivas).

use std::sync::Arc;

use uuid::Uuid;

use crate::comandos::run::{construir_harness_con, HarnessCli, OpcionesRun};

fn harness_con(razonamiento: Option<&str>, max_ventana: Option<u32>) -> HarnessCli {
    let persistencia = Arc::new(crate::persistencia::PersistenciaMemoria::nuevo());
    let programador = Arc::new(crate::persistencia::ProgramadorMemoria::nuevo());
    construir_harness_con(
        &OpcionesRun {
            razonamiento: razonamiento.map(str::to_string),
            max_ventana,
            ..OpcionesRun::default()
        },
        persistencia,
        programador,
        Uuid::new_v4(),
    )
}

#[test]
fn sin_ventana_se_conserva_el_default_del_core() {
    let h = harness_con(None, None);
    assert_eq!(h.config.contexto.max_ventana, 128_000);
    assert_eq!(h.runtime.turno_config.contexto.max_ventana, 128_000);
}

#[test]
fn ventana_del_desktop_se_inyecta_antes_del_runtime() {
    let h = harness_con(None, Some(150_000));
    assert_eq!(h.config.contexto.max_ventana, 150_000);
    assert_eq!(h.runtime.turno_config.contexto.max_ventana, 150_000);
}

#[test]
fn ventana_bajo_el_piso_se_ignora() {
    let h = harness_con(None, Some(1_000));
    assert_eq!(h.config.contexto.max_ventana, 128_000);
    assert_eq!(h.runtime.turno_config.contexto.max_ventana, 128_000);
}

#[test]
fn razonamiento_medio_llega_al_runtime() {
    let h = harness_con(Some("medium"), None);
    assert_eq!(
        h.runtime.turno_config.nivel_razonamiento.as_deref(),
        Some("medium")
    );
}

#[test]
fn razonamiento_desconocido_se_ignora() {
    let h = harness_con(Some("turbo"), None);
    assert_eq!(h.runtime.turno_config.nivel_razonamiento, None);
}

#[test]
fn max_turns_por_defecto_sin_tope_llega_al_runtime() {
    let h = harness_con(None, None);
    assert_eq!(h.config.max_turns, None);
    assert_eq!(h.runtime.turno_config.max_turns, None);
}
