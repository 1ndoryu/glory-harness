//! # glory-harness-core
//!
//! Núcleo de IA agnóstico extraíble (plan 318A-13). Este crate **no conoce** a
//! task ni a ningún consumidor: no importa `AppState`, `PgPool` ni tablas
//! `agente_*`; la persistencia entra por el puerto [`AgentPersistence`], la
//! búsqueda web por [`WebSearchProvider`] y los proveedores LLM por
//! [`ProviderPort`].
//!
//! La frontera se documenta en `README.md` (sección «Frontera»); los eventos
//! del turno en [`crate::evento::AgenteEvento`].

#![forbid(unsafe_code)]

/* [059A-S4] Organización por dominio (glory-sentinel directorio-abarrotado).
 * Cada grupo es un submódulo que re-declara sus hijos; el glob los
 * re-exporta en la raíz del crate, de modo que los paths internos
 * (`crate::tool::…`) y los de los consumidores (`glory_harness_core::tool`)
 * siguen resolviendo sin tocar ningún `use`. */
mod contrato;
mod entorno;
mod git;
mod herramientas;
mod nucleo;
mod politica;
mod tareas_programadas;

pub use contrato::*;
pub use entorno::{aplicar_entorno_minimo, filtrar_entorno};
/// [139A-8 F5n/S8] Servicio Git único (los adaptadores Tauri/web delegan).
pub use git::{
    descubrir_repos, EntradaGit, ErrorGit, EstadoGit, PoliticaGit, RepoGit, ServicioGit,
    MAX_REPOS_DESCUBIERTOS, PROFUNDIDAD_REPOS,
};
pub use herramientas::*;
pub use nucleo::*;
pub use politica::*;
pub use tareas_programadas::*;

/// Errores propios del núcleo (sin dependencia de `AppError` de task).
pub use error::{Error as HarnessError, Result as HarnessResult};
/// Frontera de puertos (traits) que define el núcleo y que el consumidor
/// implementa. Ver [`ports`].
pub use ports::{
    AgentPersistence, AmbitoMemoria, Automatizable, Capturable, ColaTareas, ContenidoWeb,
    EjecutorComando, InfoConsola, MemoriaEntrada, NavegadorBase, NavegadorPort,
    OrigenConsola, PersistenciaAuditoria,
    PersistenciaMemoria, PersistenciaSkills, PersistenciaTurnos, ProgramadorTareas,
    ProveedorMemoria, ProviderPort, Scriptable, SkillEntrada, SoportaAmbitos, SoportaSkills,
    TranscriptConsola, WebFetchProvider, WebSearchProvider,
};

/// Versión del contrato de puertos y eventos.
pub const CONTRATO_VERSION: &str = "1.0.0";
