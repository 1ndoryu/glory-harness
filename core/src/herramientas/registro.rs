/* [139A-8 F4/S1] Contrato `AgentTool` + `AgentToolRegistry` (extraído de
 * `tool.rs` sin cambios de semántica).
 *
 * [29-08-2026] Framework de tools del agente (plan-agente-ia-plugin, Fase 0).
 * OCP: las tools se registran en `AgentToolRegistry`; el runtime solo conoce el
 * trait. El LLM solo ve el JSON Schema; el runtime solo ve `ejecutar`.
 *
 * Portado a Glory Harness (plan 318A-13, Fase 1c): el contexto ya no lleva
 * tipos concretos de task (`PgPool`, `WebSearchService`, `LlmProviderService`)
 * sino puertos del núcleo. Las tools de dominio del consumidor (crear_tarea,
 * crear_habito, ...) reciben sus servicios por `dominio` (slot opaco que el
 * consumidor downcastea); el núcleo nunca lo interpreta (DIP). */

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use async_trait::async_trait;
use serde_json::Value;

use super::contexto::AgentToolContext;
use super::resultado::AgentToolResult;
use crate::aprobacion::{PeticionAprobacion, RespuestaAprobacion};
use crate::error::{Error, Result};
use crate::permiso::{es_tool_propuesta, permiso_por_modo, resolver_permiso, Permiso};
use crate::ports::McpProveedor;
use crate::pregunta::PreguntaPendiente;
use crate::regla::{categorias_core, Clasificador, ReglaPermiso};
use crate::sandbox::SandboxArchivos;
use crate::todo::TodoCompartida;

/// Contrato de una tool del agente. `schema` es JSON Schema (objeto con
/// `properties`/`required`); el runtime valida los argumentos contra él antes
/// de ejecutar.
#[async_trait]
pub trait AgentTool: Send + Sync {
    /// Id dinámico desde 1c/Bl2: las tools MCP (`mcp_<servidor>_<tool>`) no
    /// pueden devolver un `&'static str`; el registro indexa por `String`.
    fn id(&self) -> &str;
    fn descripcion(&self) -> &str;
    fn schema(&self) -> Value;
    /// ¿Tiene efectos (escribe/borra)? Las tools con efecto en modo
    /// predeterminado requieren aprobación (diferenciado por la política de
    /// modos, sección 9.2). Por defecto false: la mayoría de las tools de
    /// dominio del v1 son de datos propios y se auditan, no se bloquean.
    fn efecto(&self) -> bool {
        false
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult>;
}

/// Registro de tools: registrar_tool() en el arranque; listar_schemas() para el
/// request al LLM; ejecutar() con validación de schema.
pub struct AgentToolRegistry {
    tools: HashMap<String, Box<dyn AgentTool>>,
    /// Sandbox compartido (Fase 2). Se fija una vez por runtime; el runtime lo
    /// inyecta en el contexto al ejecutar tools.
    sandbox_archivos: Option<Arc<SandboxArchivos>>,
    /// Store del plan `todo` (318A-15 F5), mismo patrón que el sandbox.
    todo: Option<TodoCompartida>,
    /// [318A-15 F3] Overrides de permiso por conversación: `Arc` compartido
    /// (el runtime se clona el registro y ambos deben ver los mismos
    /// overrides). `None` (eliminado) → vuelve al default del modo.
    overrides: Arc<RwLock<HashMap<String, Permiso>>>,
    /// [318A-16 F1] Reglas v2 por categoría+patrón (ver `regla.rs`): lista
    /// ordenada por inserción, última coincidencia gana. `Arc` compartido por
    /// el mismo motivo que `overrides` (clones del registro en subagentes).
    reglas: Arc<RwLock<Vec<ReglaPermiso>>>,
    /// [318A-16 F1] Clasificadores de las tools del núcleo: de los argumentos
    /// de una llamada a su (categoría derivada, patrón). Las tools del
    /// consumidor sin entrada caen a su id como clave con patrón `*`.
    clasificadores: HashMap<String, Clasificador>,
    /// [318A-16 F1] Categoría estática de cada tool del núcleo (para la clave
    /// de resolución cuando la llamada no lleva argumento clasificable y para
    /// el ocultado de schema por regla deny de categoría).
    categorias: HashMap<String, &'static str>,
    /// [318A-16 F2] Peticiones de aprobación pendientes por `id` (canal
    /// explícito de respuesta). Arc compartido con los clones del registro.
    pendientes: Arc<RwLock<HashMap<String, PeticionAprobacion>>>,
    /// [318A-16 F2] Tokens de "permitir una vez" como (categoría, patrón) de
    /// la clase aprobada: se consumen en la primera llamada cuya clave
    /// coincida (una vez, sin regla persistente).
    una_vez: Arc<RwLock<Vec<(String, String)>>>,
    /// [04-09-2026 B3-F1] Preguntas pendientes de `ask_user` por `id` (canal
    /// explícito, mismo patrón que `pendientes`): la UI las muestra y la
    /// respuesta llega como nuevo mensaje de usuario. Arc compartido con los
    /// clones del registro.
    preguntas: Arc<RwLock<HashMap<String, PreguntaPendiente>>>,
    /// [129A-3] Espera de aprobación dentro del turno (opt-in del desktop):
    /// el turno pausa en la petición y continúa al responder, sin reenvío.
    /// Apagado por defecto: CLI/TUI/daemon/web conservan entre-turnos.
    espera_en_turno: Arc<AtomicBool>,
    /// [129A-3] Canales de despertar por `id` de petición: el turno en
    /// espera recibe la respuesta sin re-ejecutar ni reenviar. Solo existen
    /// en modo espera; el resto de modos no crea entradas. Arc compartido.
    esperas: Arc<Mutex<HashMap<String, tokio::sync::oneshot::Sender<RespuestaAprobacion>>>>,
}

impl Default for AgentToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentToolRegistry {
    #[must_use]
    pub fn new() -> Self {
        let mut clasificadores = HashMap::new();
        let mut categorias = HashMap::new();
        /* [318A-16 F1] Tabla estática de clasificación de las tools del
         * núcleo (semántica central, no por-tool para no acoplar cada tool a
         * la política de permisos). */
        for (tool_id, categoria, clasificador) in categorias_core() {
            categorias.insert(tool_id.to_string(), categoria);
            if let Some(cl) = clasificador {
                clasificadores.insert(tool_id.to_string(), cl);
            }
        }
        Self {
            tools: HashMap::new(),
            sandbox_archivos: None,
            todo: None,
            overrides: Arc::new(RwLock::new(HashMap::new())),
            reglas: Arc::new(RwLock::new(Vec::new())),
            clasificadores,
            categorias,
            pendientes: Arc::new(RwLock::new(HashMap::new())),
            una_vez: Arc::new(RwLock::new(Vec::new())),
            preguntas: Arc::new(RwLock::new(HashMap::new())),
            espera_en_turno: Arc::new(AtomicBool::new(false)),
            esperas: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn registrar(&mut self, tool: Box<dyn AgentTool>) {
        self.tools.insert(tool.id().to_string(), tool);
    }

    /// [Bloque 3, F2] Registra las tools de un servidor MCP: una tool
    /// `mcp_<servidor>_<herramienta>` por herramienta listada, con la
    /// categoría `mcp` (permisos F3: efecto=true → ask en predeterminado,
    /// deny en meta/plan, allow en autónomo) y su schema declarado por el
    /// servidor. Fail-closed: un error de transporte/lista propaga y el
    /// consumidor decide omitir el servidor; sin proveedor no hay tools MCP.
    pub async fn registrar_mcp(
        &mut self,
        servidor: &str,
        proveedor: Arc<dyn McpProveedor>,
    ) -> Result<()> {
        let herramientas = proveedor.listar_herramientas().await?;
        let prefijo = crate::mcp::sanitizar_id(servidor);
        for herramienta in herramientas {
            let id = format!(
                "mcp_{}_{}",
                prefijo,
                crate::mcp::sanitizar_id(&herramienta.nombre)
            );
            self.categorias.insert(id.clone(), crate::regla::CAT_MCP);
            self.tools.insert(
                id.clone(),
                Box::new(crate::mcp::ToolMcpAdapter::nuevo(
                    id,
                    herramienta,
                    Arc::clone(&proveedor),
                )),
            );
        }
        Ok(())
    }

    /// Fija el sandbox de archivos del runtime (solo AGENTE_MODO=local).
    pub fn registrar_sandbox(&mut self, sandbox: Arc<SandboxArchivos>) {
        self.sandbox_archivos = Some(sandbox);
    }

    #[must_use]
    pub fn sandbox(&self) -> Option<Arc<SandboxArchivos>> {
        self.sandbox_archivos.clone()
    }

    /// Fija la store compartida del plan `ListaTodo` del runtime (318A-15 F5).
    pub fn registrar_todo(&mut self, todo: TodoCompartida) {
        self.todo = Some(todo);
    }

    #[must_use]
    pub fn todo(&self) -> Option<TodoCompartida> {
        self.todo.clone()
    }

    #[must_use]
    pub fn ids(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.tools.keys().map(String::as_str).collect();
        ids.sort_unstable();
        ids
    }

    /// Schemas en formato OpenAI `tools` para el request al LLM. [318A-15 F3]
    /// El `deny` silencioso se aplica AQUÍ: una tool denegada no aparece en el
    /// schema (el modelo no la ve; no solo policy). `solo_ids` filtra el
    /// subconjunto del turno (web/recordatorios apagados); el deny se aplica
    /// después, sobre el conjunto ya filtrado.
    #[must_use]
    pub fn schemas_openai(&self, solo_ids: Option<&[&str]>, modo: &str) -> Vec<Value> {
        let mut schemas: Vec<Value> = self
            .tools
            .iter()
            .filter(|(id, _)| {
                solo_ids
                    .map(|ids| ids.contains(&id.as_str()))
                    .unwrap_or(true)
            })
            .filter(|(id, _)| {
                /* deny silencioso: override `deny`, modo meta con efecto o
                 * regla v2 deny con patrón `*` (opencode `visibleTools`) — la
                 * tool no se ofrece (no solo policy). */
                !self.esta_denegada(id, modo)
            })
            .map(|(id, tool)| {
                /* [V62] `function` se arma aparte: el `json!` anidado dentro
                 * del closure pasaba de 4 niveles de llaves. */
                let funcion = serde_json::json!({
                    "name": id,
                    "description": tool.descripcion(),
                    "parameters": tool.schema(),
                });
                serde_json::json!({"type": "function", "function": funcion})
            })
            .collect();
        schemas.sort_by(|a, b| {
            a["function"]["name"]
                .as_str()
                .unwrap_or("")
                .cmp(b["function"]["name"].as_str().unwrap_or(""))
        });
        schemas
    }

    /// ¿La tool tiene efectos (escribe/borra)? Para la política de modos.
    #[must_use]
    pub fn tiene_efecto(&self, tool_id: &str) -> bool {
        self.tools.get(tool_id).map(|t| t.efecto()).unwrap_or(false)
    }

    /* [318A-16 F1] Reglas v2: `establecer_regla` agrega al final (las
     * aprobaciones de la sesión se escriben después de las reglas de
     * configuración → última coincidencia gana). */

    /// Agrega una regla de permiso por categoría+patrón (F1). Se apila al
    /// final de la lista: la última coincidencia decide (findLast opencode).
    pub fn establecer_regla(&self, regla: ReglaPermiso) {
        let mut guard = self.reglas.write().unwrap_or_else(|p| p.into_inner());
        guard.push(regla);
    }

    /// Reglas vigentes (para la UI de F2 y tests deterministas).
    #[must_use]
    pub fn reglas(&self) -> Vec<ReglaPermiso> {
        self.reglas
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// [318A-16 F2] Siembra una aprobación de UNA vez (categoría + patrón
    /// exacto derivado) sin petición pendiente. Lo usan los consumidores cuyo
    /// runtime se reconstruye por turno (PT): el "Permitir una vez" se
    /// persiste al final del turno anterior y se reinyecta aquí antes de que
    /// el siguiente stream evalúe la misma llamada.
    pub fn aprobacion_una_vez(&self, categoria: impl Into<String>, patron: impl Into<String>) {
        self.una_vez
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .push((categoria.into(), patron.into()));
    }

    /// Claves de resolución de una llamada en orden de especificidad:
    /// 1. (categoría derivada del argumento, patrón concreto) si hay
    ///    clasificador para la tool y el argumento aplica;
    /// 2. (categoría estática de la tool, `*`);
    /// 3. (id de la tool, `*`) — herramientas del consumidor sin clasificar.
    fn claves_para(&self, tool_id: &str, args: &Value) -> Vec<(String, String)> {
        let mut claves: Vec<(String, String)> = Vec::new();
        if let Some(clasificador) = self.clasificadores.get(tool_id) {
            if let Some(derivada) = clasificador(args) {
                claves.push(derivada);
            }
        }
        if let Some(categoria) = self.categorias.get(tool_id) {
            claves.push((categoria.to_string(), "*".to_string()));
        }
        claves.push((tool_id.to_string(), "*".to_string()));
        claves
    }

    /* [318A-15 F3] Permisos por tool con herencia default-del-modo y override
     * por conversación. El override vive en un `Arc` compartido: el runtime
     * clona el registro en `nuevo()` y ambos comparten el mismo mapa, así la
     * conversación puede establecer overrides sin reconstruir el registro. */

    /// Override de permiso de una tool para esta conversación (F3).
    /// `Some(Permiso)` reemplaza al default del modo; `None` lo restaura.
    pub fn establecer_permiso(&self, tool_id: &str, permiso: Option<Permiso>) {
        let mut guard = self.overrides.write().unwrap_or_else(|p| p.into_inner());
        match permiso {
            Some(p) => {
                guard.insert(tool_id.to_string(), p);
            }
            None => {
                guard.remove(tool_id);
            }
        }
    }

    /// Permiso efectivo de una tool para esta conversación: override si
    /// existe; si no, default del modo actual según tenga efecto o no.
    /// (Sin argumentos: cubre F3 y el ocultado de schema por reglas.)
    #[must_use]
    pub fn permiso_para(&self, tool_id: &str, modo: &str) -> Permiso {
        self.permiso_para_llamada(tool_id, &Value::Null, modo)
    }

    /// [318A-16 F1] Permiso efectivo de una LLAMADA concreta: clasifica los
    /// argumentos, evalúa las reglas v2 sobre la clave más específica que
    /// tenga coincidencias y resuelve contra override de conversación y
    /// default del modo (orden en `resolver_permiso`).
    #[must_use]
    pub fn permiso_para_llamada(&self, tool_id: &str, args: &Value, modo: &str) -> Permiso {
        /* [318A-16 F5] Modo plan: las tools de propuesta (escritura de
         * archivos) quedan `allow` para que registren su diff en la store
         * del plan en vez de aplicarlo; el resto de efectos siguen `deny`
         * (semántica de meta, ver `plan.rs`). */
        let default = if modo == "plan" && es_tool_propuesta(tool_id) {
            Permiso::Allow
        } else {
            permiso_por_modo(modo, self.tiene_efecto(tool_id))
        };
        let override_conv = self
            .overrides
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .get(tool_id)
            .copied();
        if override_conv == Some(Permiso::Deny) {
            /* Fail-closed: la denegación de conversación no se abre con
             * reglas (orden 1 de `resolver_permiso`). */
            return Permiso::Deny;
        }
        let claves = self.claves_para(tool_id, args);
        /* [318A-16 F2] Aislamiento de clases: una llamada CLASIFICADA (clave
         * derivada del argumento) se resuelve SOLO contra su clase derivada.
         * Las claves estáticas (categoría de la tool con patrón `*`, id de la
         * tool) son el fallback para llamadas SIN clasificar; evaluarlas aquí
         * filtraría reglas de clase amplias (p. ej. `escritura:**` creada por
         * "permitir siempre") hacia otra clase (escritura_fuera_repo) a través
         * del patrón estático `*` (que `**` coincide). */
        let hay_clave_derivada = self
            .clasificadores
            .get(tool_id)
            .is_some_and(|cl| cl(args).is_some());
        let limite = if hay_clave_derivada { 1 } else { claves.len() };
        /* [318A-16 F2] "Permitir una vez": el token de la clase aprobada se
         * consume en la primera llamada cuya clave coincida y NO vuelve a
         * preguntar en ese mismo turno. */
        {
            let mut tokens = self.una_vez.write().unwrap_or_else(|p| p.into_inner());
            if let Some(pos) = tokens
                .iter()
                .position(|(cat, pat)| claves[..limite].iter().any(|(c, p)| c == cat && p == pat))
            {
                tokens.remove(pos);
                return Permiso::Allow;
            }
        }
        let reglas = self.reglas.read().unwrap_or_else(|p| p.into_inner());
        for (categoria, patron) in claves.into_iter().take(limite) {
            let coincidentes = crate::regla::reglas_coincidentes(&categoria, &patron, &reglas);
            if !coincidentes.is_empty() {
                return resolver_permiso(default, override_conv, &coincidentes);
            }
        }
        resolver_permiso(default, override_conv, &[])
    }

    /// ¿La tool está denegada (`deny`) en esta conversación? El runtime usa
    /// este gate tanto para retirarla del schema como para denegar si llega a
    /// proponerse.
    #[must_use]
    pub fn esta_denegada(&self, tool_id: &str, modo: &str) -> bool {
        self.permiso_para(tool_id, modo) == Permiso::Deny
    }

    /* [318A-16 F2] Canal de aprobación explícito: peticiones con `id` y
     * respuesta de tres vías (Rechazar / Permitir / Permitir siempre). El
     * estado vive aquí (Arc compartido) para que la conversación responda
     * entre turnos sin reconstruir el registro. */

    /// Clasificación presentable de una llamada (la clave más específica F1,
    /// "categoría:patrón" o "tool:*") para el evento y la UI.
    #[must_use]
    pub fn clasificar_llamada(&self, tool_id: &str, args: &Value) -> String {
        match self.claves_para(tool_id, args).first() {
            Some((cat, pat)) => format!("{cat}:{pat}"),
            None => format!("{tool_id}:*"),
        }
    }

    /* [129A-3] Modo de espera en turno: el desktop lo activa tras abrir la
     * sesión; el resto de consumidores conserva el entre-turnos heredado. */

    /// Activa la pausa del turno en cada petición de aprobación (solo
    /// desktop; por defecto apagado para no colgar CLI/TUI/daemon/web, que
    /// resuelven entre turnos).
    pub fn fijar_espera_aprobacion_en_turno(&self, activar: bool) {
        self.espera_en_turno.store(activar, Ordering::Relaxed);
    }

    /// ¿Este runtime pausa el turno en cada petición hasta responder?
    #[must_use]
    pub fn espera_aprobacion_en_turno(&self) -> bool {
        self.espera_en_turno.load(Ordering::Relaxed)
    }

    /// Registra una petición de aprobación pendiente (una por tool: la nueva
    /// deja obsoleta la anterior sin responder si el turno siguió adelante;
    /// su canal de espera —si lo tenía— se retira con ella). En modo espera
    /// crea además el canal de despertar y devuelve su receptor (`None` en
    /// modo entre-turnos, donde nadie aguarda).
    pub fn registrar_peticion(
        &self,
        peticion: PeticionAprobacion,
    ) -> Option<tokio::sync::oneshot::Receiver<RespuestaAprobacion>> {
        let id = peticion.id.clone();
        let tool = peticion.tool.clone();
        let obsoletas: Vec<String> = {
            let mut guard = self.pendientes.write().unwrap_or_else(|p| p.into_inner());
            let obsoletas: Vec<String> = guard
                .iter()
                .filter(|(_, p)| p.tool == tool)
                .map(|(id, _)| id.clone())
                .collect();
            guard.retain(|_, p| p.tool != tool);
            guard.insert(id.clone(), peticion);
            obsoletas
        };
        /* Los canales de las obsoletas ya no tienen a nadie aguardando (el
         * turno que las registró siguió adelante): se retiran para no
         * acumular emisores huérfanos. */
        if !obsoletas.is_empty() {
            if let Ok(mut guard) = self.esperas.lock() {
                /* [V62] `retain` en una línea: el `for` dentro de dos `if`
                 * pasaba de 4 niveles de llaves. */
                guard.retain(|clave, _| !obsoletas.contains(clave));
            }
        }
        if !self.espera_aprobacion_en_turno() {
            return None;
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        if let Ok(mut guard) = self.esperas.lock() {
            guard.insert(id, tx);
        }
        Some(rx)
    }

    /// Peticiones pendientes sin responder (la UI las muestra mientras
    /// existan; se retiran al responder).
    #[must_use]
    pub fn peticiones_pendientes(&self) -> Vec<PeticionAprobacion> {
        let mut v: Vec<_> = self
            .pendientes
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .cloned()
            .collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }

    /// Responde una petición pendiente aplicando la decisión y retirándola de
    /// la cola. `Aprobar` deja un token de una vez (clase derivada);
    /// `Siempre`/`Rechazar` crean la regla F1 de esa clase (la última regla
    /// coincide primero: la decisión del usuario manda sobre reglas previas).
    /// [129A-3] Si el turno aguarda esta petición (modo espera), se le
    /// despierta con la respuesta ADEMÁS de aplicar token/regla: el turno
    /// ejecuta directamente lo aprobado, así que `Aprobar` no deja token en
    /// ese caso (la ejecución directa YA es la única vez); en modo
    /// entre-turnos el token se conserva porque la ejecución ocurre en el
    /// turno siguiente.
    /// [129A-5] Devuelve si se despertó a un turno en espera (`false` =
    /// respuesta aplicada pero sin nadie aguardando: turno ya cerrado o modo
    /// entre-turnos; el llamante no debe prometer ejecución en curso).
    pub fn responder_peticion(
        &self,
        id: &str,
        respuesta: RespuestaAprobacion,
    ) -> std::result::Result<bool, String> {
        let peticion = {
            let mut guard = self.pendientes.write().unwrap_or_else(|p| p.into_inner());
            guard.remove(id).ok_or_else(|| {
                format!("petición de aprobación desconocida o ya respondida: {id}")
            })?
        };
        let despertar = self
            .esperas
            .lock()
            .map(|mut guard| guard.remove(id))
            .unwrap_or(None);
        let habia_espera = despertar.is_some();
        let clave = self
            .claves_para(&peticion.tool, &peticion.argumentos)
            .into_iter()
            .next()
            .unwrap_or_else(|| (peticion.tool.clone(), "*".to_string()));
        match &respuesta {
            RespuestaAprobacion::Aprobar => {
                self.registrar_aprobacion_una_vez(clave, habia_espera);
            }
            RespuestaAprobacion::Sesion
            | RespuestaAprobacion::Siempre
            | RespuestaAprobacion::Rechazar
            | RespuestaAprobacion::RechazarConNota(_) => {
                self.registrar_regla_clase(&respuesta, &clave);
            }
        }
        /* Despierta al turno en espera DESPUÉS de aplicar token/regla, para
         * que al reanudarse vea estado consistente si re-evalúa permisos. */
        if let Some(tx) = despertar {
            let _ = tx.send(respuesta);
        }
        Ok(habia_espera)
    }

    /// [V62] Aprobar: token de la clase EXACTA (categoría + valor). Solo en
    /// modo entre-turnos: en modo espera la ejecución directa del turno
    /// reanudado ya consume la única vez. Extraído de `responder` para no
    /// pasar de 4 niveles de llaves.
    fn registrar_aprobacion_una_vez(&self, clave: (String, String), habia_espera: bool) {
        if habia_espera {
            return;
        }
        self.una_vez
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .push(clave);
    }

    /// [V62] Sesión/Siempre/Rechazar = CLASE (categoría derivada, `**`): la categoría
    /// ya separa escritura/escritura_fuera_repo/lectura_fuera_repo/red/...;
    /// `**` cubre cualquier valor de esa clase sin abrir la tool entera.
    /// (Plan: "no exactamente el mismo comando sino tipos de comando".)
    fn registrar_regla_clase(&self, respuesta: &RespuestaAprobacion, clave: &(String, String)) {
        if let Some(regla) = respuesta.regla_para(&clave.0, "**") {
            self.establecer_regla(regla);
        }
    }

    /* [04-09-2026 B3-F1] Canal de preguntas de `ask_user`: registrar,
     * listar y consumir. La respuesta NO se almacena (llega como nuevo
     * mensaje de usuario); consumir = retirar la pendiente. */

    /// Registra una pregunta pendiente al usuario.
    pub fn registrar_pregunta(&self, pregunta: PreguntaPendiente) {
        self.preguntas
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .insert(pregunta.id.clone(), pregunta);
    }

    /// Preguntas pendientes sin responder (la UI las muestra; se retiran al
    /// recibir la respuesta del usuario en un nuevo turno).
    #[must_use]
    pub fn preguntas_pendientes(&self) -> Vec<PreguntaPendiente> {
        let mut v: Vec<_> = self
            .preguntas
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .values()
            .cloned()
            .collect();
        v.sort_by(|a, b| a.id.cmp(&b.id));
        v
    }

    /// Consume una pregunta pendiente. `Err` si el id es desconocido o ya fue
    /// respondido.
    pub fn responder_pregunta(&self, id: &str) -> std::result::Result<(), String> {
        let mut guard = self.preguntas.write().unwrap_or_else(|p| p.into_inner());
        if guard.remove(id).is_some() {
            Ok(())
        } else {
            Err(format!("pregunta desconocida o ya respondida: {id}"))
        }
    }

    pub async fn ejecutar(
        &self,
        tool_id: &str,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let tool = self
            .tools
            .get(tool_id)
            .ok_or_else(|| Error::ToolDesconocida(tool_id.to_string()))?;
        validar_contra_schema(tool.schema(), &argumentos)?;
        tool.ejecutar(ctx, argumentos).await
    }
}

/// Validación mínima de JSON Schema (object + properties + required). Suficiente
/// para el contrato declarativo de v1; se puede ampliar sin romper el trait.
fn validar_contra_schema(schema: Value, argumentos: &Value) -> Result<()> {
    if !argumentos.is_object() {
        return Err(Error::Argumentos(
            "Los argumentos de la tool deben ser un objeto JSON".into(),
        ));
    }
    /* [V62] `let ... else` en vez de dos `if let` anidados (bajaba a 5
     * niveles de llaves). */
    let Some(requeridos) = schema.get("required").and_then(Value::as_array) else {
        return Ok(());
    };
    for requerido in requeridos {
        let Some(nombre) = requerido.as_str() else {
            continue;
        };
        if argumentos.get(nombre).is_none() {
            return Err(Error::Argumentos(format!(
                "Falta el argumento requerido: {nombre}"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests_registro.rs"]
mod tests;
