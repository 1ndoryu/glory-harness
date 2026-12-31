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

#[test]
fn sentinela_se_carga_del_workspace_y_por_defecto_esta_apagada() {
    let dir = std::env::temp_dir().join(format!(
        "gh-v28-cli-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("tmp");
    let config = crate::comandos::run::turno_config_default(Some(dir.clone()));
    assert!(!config.sentinela.habilitada);
    std::fs::write(
        dir.join("glory-harness.toml"),
        "[sentinela]\nhabilitada = true\npre_done = true\n",
    )
    .expect("write");
    let config = crate::comandos::run::turno_config_default(Some(dir.clone()));
    assert!(config.sentinela.habilitada);
    assert!(config.sentinela.pre_done);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v86_permitir_preguntas_sigue_al_perfil_durable() {
    use crate::comandos::run::construir_harness_con_impl;
    use glory_harness_core::ports::AmbitoMemoria;
    use glory_harness_core::tool::AgentToolRegistry;

    let durable = harness_con(None, None);
    assert!(durable.config.permitir_preguntas);
    let efimero = construir_harness_con_impl(
        &OpcionesRun::default(),
        Arc::new(crate::persistencia::PersistenciaMemoria::nuevo()),
        Arc::new(crate::persistencia::ProgramadorMemoria::nuevo()),
        Uuid::new_v4(),
        AmbitoMemoria::Global,
        AgentToolRegistry::new(),
        false,
    );
    assert!(!efimero.config.permitir_preguntas);
    assert!(!efimero.runtime.turno_config.permitir_preguntas);
}
