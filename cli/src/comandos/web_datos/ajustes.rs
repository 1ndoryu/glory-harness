//! [V101] `GET/PATCH /api/v1/session/{id}/ajustes` — agregado de solo
//! lectura que alimenta el panel Ajustes (`24CA-1` C5): `[sentinela]` vigente
//! con sus reglas, permisos guardados, hooks, servidores MCP, memorias del
//! ámbito activo y meta activa. El `PATCH` enciende o apaga `[sentinela]`
//! (persistido en la BD, con efecto tras reconstruir el runtime) y quita una
//! regla de permiso guardada.

use std::path::{Path as RutaFichero, PathBuf};
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, Method},
    Json,
};
use glory_harness_core::hooks::ComandoGancho;
use glory_harness_core::ports::{AgentPersistence, AmbitoMemoria, MemoriaEntrada};
use glory_harness_core::sentinela::{SentinelaConfig, ARCHIVO_CONFIG};
use serde::Deserialize;
use serde_json::Value;

use super::super::web::autorizar_sesion;
use super::{error, sesion_y_comun, ApiError, AppState, SesionWeb};
use crate::servicio::reglas_permiso;
use crate::servicio::sesion_config::leer_sentinela_habilitada;
use crate::servicio::SesionComun;

/// Topes de salida del agregado (el panel no necesita más y acota la respuesta).
const MAX_PERMISOS: usize = 50;
const MAX_MCP: usize = 20;
const MAX_MEMORIAS: usize = 30;
const MAX_TEXTO: usize = 240;
const MAX_ARGUMENTOS: usize = 16;

#[derive(Debug, Deserialize)]
pub(crate) struct ParcheAjustes {
    /// Interruptor de `[sentinela]`; `None` = no se toca.
    pub(crate) sentinela_habilitada: Option<bool>,
    /// Regla guardada a quitar (categoría y patrón exactos).
    pub(crate) quitar_permiso: Option<QuitarPermiso>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct QuitarPermiso {
    pub(crate) categoria: String,
    pub(crate) patron: String,
}

#[derive(Debug, Deserialize)]
struct ServidorMcpConfig {
    nombre: String,
    comando: String,
    #[serde(default)]
    argumentos: Vec<String>,
}

/// Recorta un texto libre a `max` caracteres para que una memoria o un motivo
/// largos no dominen la respuesta.
fn recortar(texto: &str, max: usize) -> String {
    let limpio = texto.trim();
    if limpio.chars().count() <= max {
        return limpio.to_string();
    }
    let mut corto: String = limpio.chars().take(max.saturating_sub(1)).collect();
    corto.push('…');
    corto
}

/// Origen efectivo del interruptor de `[sentinela]` (misma precedencia que
/// `aplicar_opciones_al_config`: entorno > panel > archivo > defecto).
fn origen_sentinela(workspace: &str, panel: bool) -> &'static str {
    if std::env::var_os("GLORY_SENTINELA").is_some() {
        return "entorno";
    }
    if panel {
        return "panel";
    }
    if std::env::var_os("GLORY_HARNESS_CONFIG").is_some() {
        return "GLORY_HARNESS_CONFIG";
    }
    if !workspace.is_empty() && RutaFichero::new(workspace).join(ARCHIVO_CONFIG).is_file() {
        return "glory-harness.toml";
    }
    if std::env::current_dir()
        .map(|cwd| cwd.join(ARCHIVO_CONFIG).is_file())
        .unwrap_or(false)
    {
        return "glory-harness.toml";
    }
    "defecto"
}

fn sentinela_json(config: &SentinelaConfig) -> Value {
    let reglas: Vec<Value> = config
        .reglas
        .iter()
        .take(MAX_PERMISOS)
        .map(|r| {
            serde_json::json!({
                "binario": recortar(&r.binario, MAX_TEXTO),
                "motivo": recortar(&r.motivo, MAX_TEXTO),
                "sugerencia": recortar(&r.sugerencia, MAX_TEXTO),
            })
        })
        .collect();
    serde_json::json!({
        "habilitada": config.habilitada,
        "bloquear_comandos": config.bloquear_comandos,
        "analizar_escrituras": config.analizar_escrituras,
        "pre_done": config.pre_done,
        "max_tokens": config.max_tokens,
        "bloquear_git_destructivo": config.bloquear_git_destructivo,
        "bloquear_borrado_raiz": config.bloquear_borrado_raiz,
        "bloquear_pipas_shell": config.bloquear_pipas_shell,
        "reglas": reglas,
    })
}

/// Servidores MCP declarados en `GLORY_MCP_CONFIG` (mismo formato que
/// `mcp_cli`); un archivo ilegible o inválido se reporta sin tumbar el panel.
fn leer_mcp() -> (Vec<Value>, Option<String>) {
    let Some(ruta) = std::env::var_os("GLORY_MCP_CONFIG") else {
        return (Vec::new(), None);
    };
    let ruta = PathBuf::from(ruta);
    let contenido = match std::fs::read_to_string(&ruta) {
        Ok(contenido) => contenido,
        Err(e) => {
            return (
                Vec::new(),
                Some(format!("no se puede leer {}: {e}", ruta.display())),
            );
        }
    };
    let servidores: Vec<ServidorMcpConfig> = match serde_json::from_str(&contenido) {
        Ok(servidores) => servidores,
        Err(e) => return (Vec::new(), Some(format!("config MCP inválida: {e}"))),
    };
    let lista = servidores
        .into_iter()
        .take(MAX_MCP)
        .map(|s| {
            let argumentos: Vec<String> = s
                .argumentos
                .iter()
                .take(MAX_ARGUMENTOS)
                .map(|a| recortar(a, MAX_TEXTO))
                .collect();
            serde_json::json!({
                "nombre": recortar(&s.nombre, MAX_TEXTO),
                "comando": recortar(&s.comando, MAX_TEXTO),
                "argumentos": argumentos,
            })
        })
        .collect();
    (lista, None)
}

/// Meta activa: la de la conversación anclada o el borrador de la sesión.
async fn meta_activa(sesion: &Arc<SesionWeb>, comun: &SesionComun) -> Option<String> {
    let conversacion = {
        let guard = sesion.conversacion_id.lock().await;
        *guard
    };
    match conversacion {
        Some(cid) => comun
            .meta_leer(cid)
            .ok()
            .and_then(|estado| estado.texto_activo().map(str::to_owned)),
        None => {
            let borrador = sesion.meta.lock().await;
            borrador.as_deref().map(str::to_owned)
        }
    }
}

async fn ajustes_de(sesion: &Arc<SesionWeb>, comun: &SesionComun) -> Result<Value, ApiError> {
    let workspace = comun.workspace.clone();
    let mut sentinela = SentinelaConfig::cargar_para_workspace(Some(RutaFichero::new(&workspace)));
    let panel = leer_sentinela_habilitada(&comun.persistencia);
    if let Some(habilitada) = panel {
        sentinela.habilitada = habilitada;
    }
    sentinela.aplicar_override_entorno();
    let origen = origen_sentinela(&workspace, panel.is_some());
    let permisos: Vec<Value> = reglas_permiso::leer_reglas(&comun.persistencia)
        .into_iter()
        .take(MAX_PERMISOS)
        .map(|r| {
            serde_json::json!({
                "categoria": recortar(&r.categoria, MAX_TEXTO),
                "patron": recortar(&r.patron, MAX_TEXTO),
                "accion": r.accion,
            })
        })
        .collect();
    let hook = comun
        .persistencia
        .config_leer("gancho_pre_compact")
        .ok()
        .flatten()
        .and_then(|raw| serde_json::from_str::<ComandoGancho>(&raw).ok())
        .filter(|h| !h.comando.trim().is_empty());
    let meta = meta_activa(sesion, comun).await;
    let ambito = crate::comandos::memoria::ambito_de_ruta(
        Some(&comun.persistencia),
        comun.user_id,
        Some(RutaFichero::new(&workspace)),
    );
    let sqlite = Arc::clone(&comun.persistencia);
    let persistencia: Arc<dyn AgentPersistence> = sqlite;
    let mut memorias: Vec<MemoriaEntrada> = persistencia
        .memoria_listar(comun.user_id, ambito)
        .await
        .map_err(|e| error("sesion", e.to_string()))?;
    memorias.sort_by(|a, b| a.clave.cmp(&b.clave));
    let total = memorias.len();
    let entradas: Vec<Value> = memorias
        .iter()
        .take(MAX_MEMORIAS)
        .map(|m| {
            serde_json::json!({
                "clave": recortar(&m.clave, MAX_TEXTO),
                "contenido": recortar(&m.contenido, MAX_TEXTO),
                "usos": m.usos,
            })
        })
        .collect();
    let (mcp, mcp_error) = leer_mcp();
    let ambito_etiqueta = match ambito {
        AmbitoMemoria::Proyecto(_) => "proyecto",
        AmbitoMemoria::Global => "global",
    };
    Ok(serde_json::json!({
        "workspace": workspace,
        "sentinela": sentinela_json(&sentinela),
        "sentinela_origen": origen,
        "permisos": permisos,
        "hooks": { "pre_compact": hook },
        "mcp": mcp,
        "mcp_error": mcp_error,
        "memorias": { "ambito": ambito_etiqueta, "total": total, "entradas": entradas },
        "meta": { "texto": meta },
    }))
}

/// `GET /api/v1/session/{id}/ajustes` — todo el agregado de Ajustes.
pub(crate) async fn leer_ajustes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, ApiError> {
    let (sesion, comun) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let vista = ajustes_de(&sesion, &comun).await?;
    Ok(Json(serde_json::json!({ "ok": true, "ajustes": vista })))
}

/// `PATCH /api/v1/session/{id}/ajustes` — interruptor de `[sentinela]` y
/// quita de una regla guardada. Rechaza con turno en curso: reconstruir el
/// runtime a mitad de turno dejaría el turno con la política vieja.
pub(crate) async fn guardar_ajustes(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(peticion): Json<ParcheAjustes>,
) -> Result<Json<Value>, ApiError> {
    if peticion.sentinela_habilitada.is_none() && peticion.quitar_permiso.is_none() {
        return Err(error("peticion_invalida", "sin cambios en la petición"));
    }
    let (sesion, _) = autorizar_sesion(&headers, &Method::PATCH, &state, &id).await?;
    if super::turno_en_curso(&sesion).await {
        return Err(error(
            "turno_activo",
            "hay un turno en curso: espera a que termine para cambiar los ajustes",
        ));
    }
    {
        let mut comun = sesion.comun.lock().await;
        aplicar_parche(&mut comun, &peticion)?;
    }
    let (_, copia) = sesion_y_comun(&headers, &Method::GET, &state, &id).await?;
    let vista = ajustes_de(&sesion, &copia).await?;
    Ok(Json(serde_json::json!({ "ok": true, "ajustes": vista })))
}

/// Aplica el parche sobre la sesión viva (con el mutex tomado por el
/// llamador): interruptor de `[sentinela]` y quita de una regla guardada.
fn aplicar_parche(comun: &mut SesionComun, peticion: &ParcheAjustes) -> Result<(), ApiError> {
    if let Some(habilitada) = peticion.sentinela_habilitada {
        comun
            .fijar_sentinela_habilitada(habilitada)
            .map_err(|e| error("sesion", e.to_string()))?;
    }
    if let Some(quitar) = &peticion.quitar_permiso {
        let quitada =
            reglas_permiso::quitar_regla(&comun.persistencia, &quitar.categoria, &quitar.patron)
                .map_err(|e| error("sesion", e))?;
        if quitada {
            comun
                .reconfigurar(None, None, None, None)
                .map_err(|e| error("sesion", e.to_string()))?;
        }
    }
    Ok(())
}
