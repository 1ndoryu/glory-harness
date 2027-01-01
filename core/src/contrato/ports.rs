//! Puertos (traits) que definen el núcleo. El consumidor (task, WANDORIUS,
//! scripts) implementa estos traits con su propia persistencia y servicios;
//! el núcleo no sabe quién los implementa (DIP).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use uuid::Uuid;

use crate::error::Result;
use crate::evento::TokenStream;

// ---------------------------------------------------------------------------
// Persistencia (puerto del runtime)
// ---------------------------------------------------------------------------

/// Un mensaje del historial de una conversación.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MensajePersistido {
    pub id: Uuid,
    pub conversacion_id: Uuid,
    pub rol: String, // "user" | "assistant"
    pub contenido: String,
    pub creado_en: DateTime<Utc>,
}

/// Metadatos de un turno (una llamada al agente dentro de una conversación).
/// El runtime lo persiste al finalizar con las métricas de auditoría (el
/// consumidor hace UPSERT contra su tabla `agente_turnos`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnoPersistido {
    pub id: Uuid,
    pub conversacion_id: Uuid,
    pub user_id: Uuid,
    pub estado: String, // "ejecutando" | "ok" | "error" | "cancelado"
    pub resumen: Option<String>,
    pub creado_en: DateTime<Utc>,
    // Métricas de auditoría del turno (sin secretos).
    pub provider: Option<String>,
    pub modelo: Option<String>,
    pub tokens_prompt: u32,
    pub tokens_complecion: u32,
    pub tools_ejecutadas: u32,
    pub duracion_ms: u64,
    pub error: Option<String>,
}

/// Entrada de memoria persistente (clave → contenido) con metadatos de
/// auditoría ([069A-4], diseño §4.3): fecha de última escritura, origen
/// (qué turno o pasada la produjo) y uso (veces recordada + última vez).
/// Los campos nuevos llevan `#[serde(default)]`: JSON antiguo sin ellos
/// sigue parseando (compatibilidad de tienda).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoriaEntrada {
    pub clave: String,
    pub contenido: String,
    #[serde(default = "ahora_utc")]
    pub actualizada_en: DateTime<Utc>,
    #[serde(default)]
    pub origen: String,
    #[serde(default)]
    pub usos: u32,
    #[serde(default)]
    pub ultimo_uso: Option<DateTime<Utc>>,
}

/// [109A-2] Ámbito de un recuerdo: global del usuario (sin área de trabajo;
/// incluye todo lo guardado antes de esta feature) o de un proyecto concreto
/// (`workspaces.id`).
///
/// El aislamiento es **estricto**: listar el ámbito de un proyecto nunca
/// devuelve recuerdos globales ni de otro proyecto, y listar el global no ve
/// los de proyecto. La misma clave puede existir a la vez en dos proyectos
/// (son memorias distintas) y en el global.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AmbitoMemoria {
    /// Recuerdos sin proyecto asignado (legado + turnos sin área activa).
    #[default]
    Global,
    /// Recuerdos del área de trabajo indicada.
    Proyecto(Uuid),
}

impl AmbitoMemoria {
    /// `Some(id)` → ámbito de ese proyecto; `None` → global. Es la conversión
    /// que usa el consumidor cuando el turno puede no tener área activa.
    #[must_use]
    pub fn desde_proyecto(id: Option<Uuid>) -> Self {
        id.map_or(Self::Global, Self::Proyecto)
    }

    /// Identificador del proyecto (`None` en el ámbito global).
    #[must_use]
    pub fn proyecto_id(self) -> Option<Uuid> {
        match self {
            Self::Global => None,
            Self::Proyecto(id) => Some(id),
        }
    }

    /// Etiqueta estable para reportes, export y UI.
    #[must_use]
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Proyecto(_) => "proyecto",
        }
    }
}

fn ahora_utc() -> DateTime<Utc> {
    Utc::now()
}

impl MemoriaEntrada {
    /// Constructor para entradas nuevas (origen = turno o pasada que la
    /// produce; usos a cero, sin último uso).
    #[must_use]
    pub fn nueva(clave: String, contenido: String, origen: String) -> Self {
        Self {
            clave,
            contenido,
            actualizada_en: Utc::now(),
            origen,
            usos: 0,
            ultimo_uso: None,
        }
    }

    /// Entrada archivada por el curador (conservada para auditar/revertir
    /// pero invisible al agente: `prefetch` la excluye).
    #[must_use]
    pub fn archivada(&self) -> bool {
        self.origen.starts_with("archivada:")
    }
}

/// Skill persistente del agente (inyectada al prompt cuando está activa).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEntrada {
    pub id: Uuid,
    pub nombre: String,
    pub descripcion: String,
    pub instrucciones: String,
    pub activa: bool,
}

/// Tarea programada pendiente de ejecutar (scheduler).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TareaProgramadaPendiente {
    pub id: Uuid,
    pub user_id: Uuid,
    pub nombre: String,
    pub prompt: String,
    pub tipo: String,
    pub cron_expr: Option<String>,
    /// [119A-6 F2] Texto canónico `ScheduleTarea` (`clase:expresion@Zona`);
    /// `None` = fila legacy (anterior a F2): el scheduler cae al `tipo` +
    /// `cron_expr` heredados. Las filas nuevas siempre lo traen.
    #[serde(default)]
    pub programacion: Option<String>,
}

/// [318A-16 F6] Registro completo de una tarea programada (cara CRUD de la
/// tool `programar_tarea` y del subcomando `schedule`). El scheduler solo ve
/// la vista [`TareaProgramadaPendiente`]; este registro añade estado,
/// próxima ejecución y fechas para listar/cancelar/auditar.
///
/// [119A-6 F2] `programacion` (texto canónico `ScheduleTarea`) es la fuente
/// de verdad para reprogramar (tz-aware); `tipo` + `cron_expr` quedan como
/// espejo legible heredado. `zona_horaria` duplica la zona para mostrar sin
/// reparsear. `notificacion` (`fallos`, defecto 069A-3) y `reintentos`
/// (defecto 0) se persisten y validan en F2 pero duermen hasta F3 (C10).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TareaProgramada {
    pub id: Uuid,
    pub user_id: Uuid,
    pub nombre: String,
    pub prompt: String,
    /// "recurrente" | "una_vez" (+ "manual" desde F2; espejo de la clase).
    pub tipo: String,
    pub cron_expr: Option<String>,
    /// Texto canónico (`clase:expresion@Zona`); filas legacy traen "".
    #[serde(default)]
    pub programacion: String,
    /// Zona IANA (p. ej. "Europe/Madrid"); filas legacy traen "UTC".
    #[serde(default = "zona_utc_por_defecto")]
    pub zona_horaria: String,
    /// Próxima ejecución calculada (cron v1/v2); `None` = desprogramada.
    pub proxima_ejecucion: Option<DateTime<Utc>>,
    /// "pendiente" | "ejecutando" | "cancelada" | "completada" | "fallida".
    pub estado: String,
    pub creado_en: DateTime<Utc>,
    /// Política de aviso F3 (F2: se guarda y muestra, no actúa).
    #[serde(default = "notificacion_por_defecto")]
    pub notificacion: String,
    /// Reintentos tras fallo (F2: se guarda y muestra, no actúa).
    #[serde(default)]
    pub reintentos: u32,
}

fn zona_utc_por_defecto() -> String {
    "UTC".to_string()
}

fn notificacion_por_defecto() -> String {
    "fallos".to_string()
}

/// [318A-16 F6] Datos para crear una tarea programada. La próxima ejecución
/// la calcula el núcleo (lógica agnóstica de cron) antes de llamar al puerto.
///
/// [119A-6 F2] `programacion` + `zona_horaria` son obligatorios; `tipo` y
/// `cron_expr` viajan como espejo legible (los deriva el llamador desde el
/// `ScheduleTarea` ya validado).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NuevaTareaProgramada {
    pub user_id: Uuid,
    pub nombre: String,
    pub prompt: String,
    pub tipo: String,
    pub cron_expr: String,
    /// Texto canónico validado (`ScheduleTarea::texto()`).
    #[serde(default)]
    pub programacion: String,
    /// Zona IANA validada (coincide con la del texto canónico).
    #[serde(default = "zona_utc_por_defecto")]
    pub zona_horaria: String,
    pub proxima_ejecucion: DateTime<Utc>,
    /// `None` = defecto `fallos` (069A-3); solo `fallos|siempre|nunca` (F3).
    #[serde(default)]
    pub notificacion: Option<String>,
    /// `None` = 0 reintentos; tope F3 = 5.
    #[serde(default)]
    pub reintentos: Option<u32>,
}

/// [318A-16 F6] Registro de una ejecución de una tarea programada (log).
///
/// [119A-6 F2 C8] Taxonomía honesta: `resultado` es `None` = sin clasificar
/// (el ejecutor mecánico no inventa `hallazgos`/`sin_hallazgos`; esa
/// autodeclaración llega en F4). `iniciado_en`/`finalizado_en` acotan la
/// ejecución; los lectores toleran `None` en filas legacy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogTareaEjecucion {
    pub id: Uuid,
    pub tarea_id: Uuid,
    pub ok: bool,
    pub resumen: String,
    pub ejecutada_en: DateTime<Utc>,
    #[serde(default)]
    pub iniciado_en: Option<DateTime<Utc>>,
    #[serde(default)]
    pub finalizado_en: Option<DateTime<Utc>>,
    /// Clasificación declarada por la propia tarea (`hallazgos` /
    /// `sin_hallazgos` / `necesita_atencion`); `None` = sin clasificar.
    #[serde(default)]
    pub resultado: Option<String>,
}

/// Acción auditada de un turno (tool ejecutada).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccionAuditable {
    pub turno_id: Uuid,
    pub tool: String,
    pub ok: bool,
    pub resumen: String,
    pub argumentos_json: Option<String>,
    /// [039A-1 04-09 H6] Diff de líneas del cambio (file_write/file_patch)
    /// para repintar el resultado al recargar el historial. `None` si no
    /// aplica. Se persiste fuera del contexto del LLM (auditoría/UI).
    pub diff: Option<String>,
    /// [V97] Salida recortada de la tool (`recortar_salida`) para la tarjeta
    /// de la app al recargar el historial. `None` si no aplica o está vacía.
    pub salida: Option<String>,
}

/// Puerto de persistencia: **todo** acceso a estado durable del agente pasa
/// por aquí. El núcleo nunca escribe por su cuenta; el consumidor es el único
/// dueño de la base de datos (R3 del plan 318A-13).
///
/// [139A-8 F4/S3] Segregado por dominios (ISP): cada cara es un trait propio y
/// [`AgentPersistence`] es solo el compuesto. Quien solo necesita turnos ya no
/// conoce memoria/skills/scheduler.
#[async_trait]
pub trait PersistenciaTurnos: Send + Sync {
    // --- Turnos y mensajes ---
    async fn guardar_turno(&self, turno: &TurnoPersistido) -> Result<()>;
    async fn finalizar_turno(
        &self,
        turno_id: Uuid,
        estado: &str,
        resumen: Option<&str>,
    ) -> Result<()>;
    async fn guardar_mensaje(&self, mensaje: &MensajePersistido) -> Result<()>;
    /// Historial de una conversación, ordenado por `creado_en` ascendente.
    async fn listar_mensajes(&self, conversacion_id: Uuid) -> Result<Vec<MensajePersistido>>;
    /// Toca la recencia de una conversación (p. ej. al persistir la respuesta
    /// del asistente, para que el orden por `actualizado_en` sea correcto).
    async fn conversacion_tocar(&self, conversacion_id: Uuid) -> Result<()>;
}

#[async_trait]
pub trait PersistenciaAuditoria: Send + Sync {
    // --- Acciones (auditoría) ---
    async fn registrar_accion(&self, accion: &AccionAuditable) -> Result<()>;
}

#[async_trait]
pub trait PersistenciaMemoria: Send + Sync {
    // --- Memoria ---
    /// Recuerdos del usuario **en ese ámbito y solo en ese** ([109A-2]).
    async fn memoria_listar(
        &self,
        user_id: Uuid,
        ambito: AmbitoMemoria,
    ) -> Result<Vec<MemoriaEntrada>>;
    async fn memoria_upsert(
        &self,
        user_id: Uuid,
        ambito: AmbitoMemoria,
        entrada: &MemoriaEntrada,
    ) -> Result<()>;
    async fn memoria_borrar(
        &self,
        user_id: Uuid,
        ambito: AmbitoMemoria,
        clave: &str,
    ) -> Result<()>;
}

#[async_trait]
pub trait PersistenciaSkills: Send + Sync {
    // --- Skills (solo lectura para el agente) ---
    async fn skills_listar(&self, user_id: Uuid) -> Result<Vec<SkillEntrada>>;
}

/// [139A-8 F4/S4] Capacidad de listar ámbitos con recuerdos
/// ([109A-2], antes default tramposo `Ok(vec![Global])` en el monolito).
#[async_trait]
pub trait SoportaAmbitos: Send + Sync {
    /// Ámbitos con recuerdos de este usuario, para que el curador
    /// recorra todos sin dejar proyectos sin curar.
    async fn memoria_ambitos(&self, user_id: Uuid) -> Result<Vec<AmbitoMemoria>>;
}

/// [139A-8 F4/S4] Capacidad de registrar skills ([069A-4], antes default
/// tramposo `Err("no implementado")` en el monolito: peor que `todo!`, fallo
/// en runtime en vez de en compilación).
#[async_trait]
pub trait SoportaSkills: Send + Sync {
    /// Promueve un recuerdo a skill persistente (el curador la usa;
    /// el agente no: las skills del agente son de solo lectura).
    async fn skills_registrar(&self, user_id: Uuid, skill: &SkillEntrada) -> Result<()>;
}

#[async_trait]
pub trait ColaTareas: Send + Sync {
    // --- Tareas programadas (scheduler) ---
    /// Recupera tareas interrumpidas (heartbeat vencido) → 'pendiente'.
    async fn tareas_recuperar_interrumpidas(&self) -> Result<u64>;
    /// Pide las primeras `limite` tareas pendientes que tocan ejecutar.
    async fn tareas_pendientes(&self, limite: u32) -> Result<Vec<TareaProgramadaPendiente>>;
    /// Marca 'ejecutando' de forma atómica; `false` si otra réplica la tomó.
    async fn tarea_tomar(&self, id: Uuid) -> Result<bool>;
    async fn tarea_finalizar(&self, id: Uuid, ok: bool, resumen: Option<&str>) -> Result<()>;
    /// Fija la próxima ejecución (`None` desprograma, p. ej. 'una_vez').
    /// El cálculo de la fecha es lógica agnóstica del scheduler del núcleo;
    /// el consumidor solo persiste.
    async fn tarea_reprogramar(
        &self,
        id: Uuid,
        user_id: Uuid,
        proxima: Option<DateTime<Utc>>,
    ) -> Result<()>;
}

/// Compuesto de las caras de persistencia: existe para que los consumidores
/// que necesitan **todo** (runtime, sesión, curador) sigan nombrando un solo
/// tipo (`Arc<dyn AgentPersistence>`) mientras cada tienda implementa las
/// caras por separado.
///
/// La detección de capacidad es explícita (S4): [`SoportaAmbitos`] y
/// [`SoportaSkills`] NO son supertraits. `None` = la tienda no declara la
/// capacidad y el llamador decide (p. ej. el curador deja nota en vez de
/// romper la pasada); nunca se finge éxito ni se falla en runtime por defecto.
pub trait AgentPersistence:
    PersistenciaTurnos
    + PersistenciaAuditoria
    + PersistenciaMemoria
    + PersistenciaSkills
    + ColaTareas
{
    /// Devuelve la cara de ámbitos si la tienda la declara.
    fn como_soporta_ambitos(&self) -> Option<&dyn SoportaAmbitos> {
        None
    }
    /// Devuelve la cara de registro de skills si la tienda la declara.
    fn como_soporta_skills(&self) -> Option<&dyn SoportaSkills> {
        None
    }
}

/// [318A-16 F6] Puerto CRUD de tareas programadas (tool `programar_tarea` +
/// subcomando CLI `schedule`). Distinto de las operaciones del scheduler en
/// [`AgentPersistence`] (recuperar/tomar/reprogramar): este puerto es la cara
/// de gestión que el agente expone. `None` en el runtime → la tool no se
/// registra (fail-closed, como `EjecutorComando`); PT conserva su CRUD propio
/// y lo cableará aquí en una fase posterior (decisión del plan 318A-16 F6).
#[async_trait]
pub trait ProgramadorTareas: Send + Sync {
    /// Crea una tarea; devuelve su id.
    // sentinel-disable-next-line funcion-larga-rs: declaración de trait sin cuerpo (0 líneas); el medidor cuenta hasta el cierre del trait por el `;` (FP verificado: las 5 reportan el mismo bloque de 106).
    async fn tarea_crear(&self, nueva: &NuevaTareaProgramada) -> Result<Uuid>;
    /// Lista las tareas del usuario (orden de creación).
    // sentinel-disable-next-line funcion-larga-rs: declaración de trait sin cuerpo (FP, mismo bloque que `tarea_crear`).
    async fn tareas_listar(&self, user_id: Uuid) -> Result<Vec<TareaProgramada>>;
    /// Cancela una tarea del usuario; `false` si no existe o no es suya.
    // sentinel-disable-next-line funcion-larga-rs: declaración de trait sin cuerpo (FP, mismo bloque que `tarea_crear`).
    async fn tarea_cancelar(&self, id: Uuid, user_id: Uuid) -> Result<bool>;
    /// Últimos `limite` registros de ejecución de una tarea del usuario.
    // sentinel-disable-next-line funcion-larga-rs: declaración de trait sin cuerpo (FP, mismo bloque que `tarea_crear`).
    async fn tarea_logs(
        &self,
        id: Uuid,
        user_id: Uuid,
        limite: u32,
    ) -> Result<Vec<LogTareaEjecucion>>;
    /// [B3-F8a] Entrega durable de una ejecución (hermes `delivery_queue`):
    /// el ejecutor del cron la llama tras `tarea_finalizar` con el resumen
    /// del turno. Sin esta escritura no hay "cron que entrega resumen": el
    /// consumidor la persiste en su tienda (`tarea_logs` la lee).
    // sentinel-disable-next-line funcion-larga-rs: declaración de trait sin cuerpo (FP, mismo bloque que `tarea_crear`).
    async fn tarea_registrar_log(
        &self,
        id: Uuid,
        user_id: Uuid,
        ok: bool,
        resumen: &str,
    ) -> Result<()>;
}

// ---------------------------------------------------------------------------
// Búsqueda web (puerto opcional de tool)
// ---------------------------------------------------------------------------

/// Resultado de una búsqueda web.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultadoWeb {
    pub titulo: String,
    pub url: String,
    pub fragmento: String,
}

/// Puerto de búsqueda web. El consumidor aporta el servicio real (con su
/// proveedor y su límite); el núcleo solo define el contrato.
#[async_trait]
pub trait WebSearchProvider: Send + Sync {
    async fn buscar(&self, query: &str, limite: usize) -> Result<Vec<ResultadoWeb>>;
}

/// Contenido de una página descargada por `web_fetch` (límites ya aplicados
/// por el proveedor: texto acotado a `limite_bytes`, sin binarios).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContenidoWeb {
    pub url: String,
    pub titulo: Option<String>,
    pub texto: String,
    pub bytes: usize,
}

/// [Bloque 3, Fase 1] Proveedor de descarga HTTP aportado por el consumidor
/// (CLI: reqwest). `web_fetch` ≠ `web_search`: descarga UNA url a texto
/// limpio; la búsqueda devuelve resultados. Sin proveedor → error claro,
/// nunca falso éxito.
#[async_trait]
pub trait WebFetchProvider: Send + Sync {
    /// Descarga `url` y devuelve el texto legible acotado a `limite_bytes`.
    async fn obtener(&self, url: &str, limite_bytes: usize) -> Result<ContenidoWeb>;
}

// ---------------------------------------------------------------------------
// Memoria de aprendizaje (puerto + proveedor, 069A-4)
// ---------------------------------------------------------------------------

/// [069A-4] Proveedor de memoria de aprendizaje (diseño §2, misma forma que
/// `WebSearchProvider`): el núcleo no sabe dónde vive la memoria. La
/// implementación base ([`crate::memoria::MemoriaBase`]) opera sobre el
/// puerto `AgentPersistence::memoria_*`.
#[async_trait]
pub trait ProveedorMemoria: Send + Sync {
    /// Recupera contexto relevante para `query` (devolución acotada en
    /// caracteres; el núcleo la anexa al system prompt tras `[REGLAS]`).
    async fn prefetch(&self, user_id: Uuid, query: &str, limite: usize) -> Result<String>;
    /// Extrae y guarda lo aprendido del turno (devuelve lo guardado para
    /// auditoría; la persistencia viaja por `memoria_upsert`, nunca SQL).
    /// `origen` identifica qué produjo el recuerdo (`turno:run`,
    /// `tool:memoria_guardar`, ...) para auditar y depurar.
    async fn sync(
        &self,
        user_id: Uuid,
        resumen_turno: &str,
        origen: &str,
    ) -> Result<Vec<MemoriaEntrada>>;
}

// ---------------------------------------------------------------------------
// Servidor MCP (puerto de tools, Bloque 3 Fase 2)
// ---------------------------------------------------------------------------

/// Herramienta expuesta por un servidor MCP (`tools/list`). El núcleo la
/// registra como una tool `mcp_<servidor>_<herramienta>` en el registry con
/// la categoría `mcp` (permisos F3, fail-closed).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpHerramienta {
    pub nombre: String,
    pub descripcion: String,
    /// JSON Schema de entrada (`inputSchema` del servidor).
    pub schema: Value,
}

/// Puerto de servidor MCP. El núcleo trae [`crate::mcp::McpProveedorStdio`]
/// (transporte stdio JSON-RPC línea a línea); el consumidor puede aportar el
/// suyo (HTTP/SSE en una fase posterior). Sin proveedor no hay tools MCP
/// (fail-closed, mismo patrón que `EjecutorComando`).
#[async_trait]
pub trait McpProveedor: Send + Sync {
    /// Herramientas disponibles (`tools/list`).
    async fn listar_herramientas(&self) -> Result<Vec<McpHerramienta>>;
    /// Invoca una herramienta (`tools/call`) y devuelve el resultado crudo
    /// del servidor (el adaptador extrae el texto legible).
    async fn llamar(&self, herramienta: &str, argumentos: Value) -> Result<Value>;
}

// ---------------------------------------------------------------------------
// Ejecución de comandos (puerto de la tool `comando`, 318A-16 F3)
// ---------------------------------------------------------------------------

/// Resultado de ejecutar un comando (síncrono o de fondo).
#[derive(Debug, Clone, Default)]
pub struct ResultadoEjecucionComando {
    /// Código de salida del proceso (`None` si aún corre o fue matado).
    pub codigo_salida: Option<i32>,
    /// Salida capturada (stdout+stderr), ya truncada por el runner.
    pub salida: String,
    /// La salida fue truncada por el límite del runner (8 KB en el CLI).
    pub truncada: bool,
    /// ¿Corre en background? (el comando devolvió `id_fondo` de inmediato)
    pub fondo: bool,
    /// Id de la tarea de fondo (para `comando_status`/`comando_matar`).
    pub id_fondo: Option<String>,
    /// [209A-1 F1] Comando VERBATIM ejecutado (sin recorte): la UI lo
    /// muestra en la consola y lo ofrece para "abrir terminal".
    pub comando: String,
    /// [209A-1 F1] Id de la ejecución (generado por la tool, el runner lo
    /// usa como clave de registro en fondo y lo devuelve tal cual).
    pub id_ejecucion: String,
}

/// [209A-1 F1] Línea de salida en vivo de una ejecución `comando`: canal
/// en-proceso runner → tool (la tool la envuelve en
/// `AgenteEvento::ConsolaChunk` hacia el turno). Sin serializar: nunca cruza
/// la red.
#[derive(Debug, Clone)]
pub struct ChunkConsola {
    pub flujo: crate::evento::FlujoConsola,
    pub linea: String,
}

/// [219A-4] Dueño de una consola: quién la abrió. La jaula protege del
/// MODELO; el operador en loopback es otro nivel de confianza y puede abrir
/// consolas propias (shell del SO) desde la UI. Por defecto: agente.
/// Serializa en minúsculas (`agente`/`usuario`) para web y Tauri.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OrigenConsola {
    #[default]
    Agente,
    Usuario,
}

/// [209A-1 F2] Vista de una consola para `comando_lista`: vivas (aún en
/// `vivas` del runner) + recientes archivadas. Sin serializar: la tool la
/// formatea a texto para el modelo; la UI usa los eventos, no este tipo.
#[derive(Debug, Clone)]
pub struct InfoConsola {
    pub id_ejecucion: String,
    pub comando: String,
    pub conversacion_id: Uuid,
    pub viva: bool,
    pub codigo_salida: Option<i32>,
    /// Bytes retenidos en el ring (viva) o en el transcript (archivada).
    pub bytes: usize,
    /// [219A-4] Dueño (la UI etiqueta solo vivas; archivadas = Agente).
    pub origen: OrigenConsola,
}

/// [219A-3] Transcript retenido de una consola para backfill de la UI (abrir
/// la tab a mitad de turno): viva = volcado del anillo; archivada = líneas
/// del resultado guardado (flujo stdout: el archivo mezcla ambos).
/// Acotado por el runner (tope de líneas). Sin serializar en el núcleo: el
/// consumidor lo mapea a su API (web/Tauri).
#[derive(Debug, Clone)]
pub struct TranscriptConsola {
    pub id_ejecucion: String,
    pub comando: String,
    pub viva: bool,
    pub codigo_salida: Option<i32>,
    pub lineas: Vec<ChunkConsola>,
    /// [219A-4] Dueño (coherencia con `InfoConsola`).
    pub origen: OrigenConsola,
}

/// Puerto de ejecución de comandos. El núcleo define el contrato; el
/// consumidor aporta el runner real (CLI: timeout, truncado a 8 KB,
/// background con log propio). El runtime SOLO registra la tool `comando`
/// cuando este puerto está presente (fail-closed: sin runner → la tool no
/// existe y el modelo ni la ve).
#[async_trait]
pub trait EjecutorComando: Send + Sync {
    /// Ejecuta un comando. `fondo=true` devuelve de inmediato con `id_fondo`.
    async fn ejecutar(&self, comando: &str, fondo: bool) -> Result<ResultadoEjecucionComando>;
    /// [209A-1 F1] Igual que `ejecutar` pero bombea cada línea de
    /// stdout/stderr a `chunks` en vivo. `id` lo genera la tool ANTES de
    /// arrancar (para emitir `ConsolaInicio` primero): el runner lo usa como
    /// clave de registro en fondo y lo devuelve en `id_ejecucion` tal cual.
    /// [209A-1 F2] `conversacion_id` fija el ámbito de la consola (reap al
    /// cerrar la conversación). Implementación por defecto: ejecuta sin
    /// streaming (compat con runners que aún no bombean; el mock la hereda).
    async fn ejecutar_en_vivo(
        &self,
        id: &str,
        comando: &str,
        conversacion_id: Uuid,
        fondo: bool,
        chunks: tokio::sync::mpsc::UnboundedSender<ChunkConsola>,
    ) -> Result<ResultadoEjecucionComando> {
        let _ = (id, conversacion_id, chunks);
        self.ejecutar(comando, fondo).await
    }
    /// Estado/salida de una tarea de fondo (aún corriendo o final).
    async fn estado(&self, id_fondo: &str) -> Result<ResultadoEjecucionComando>;
    /// Mata una tarea de fondo.
    async fn matar(&self, id_fondo: &str) -> Result<()>;
    /// [209A-1 F2] Desacopla una consola viva del turno que la sigue: el
    /// proceso sigue corriendo y visible en `lista()` (con su anillo), pero
    /// el runner deja de intentar el envío de chunks a ese turno (ya cerrado
    /// o que cambia de foco). `NoEncontrado` si el id no es una viva.
    /// Por defecto: no soportado.
    async fn desacoplar(&self, id: &str) -> Result<()> {
        Err(crate::error::Error::NoEncontrado(format!(
            "desacoplar no soportado por este runner (id {id})"
        )))
    }
    /// [209A-1 F2] Consolas vivas primero + recientes archivadas (acotadas
    /// por el runner). Por defecto: sin registro.
    async fn lista(&self) -> Result<Vec<InfoConsola>> {
        Ok(Vec::new())
    }
    /// [219A-3] Escribe bytes al stdin de una consola viva (interactuar desde
    /// la UI con lo que el agente abrió). `NoEncontrado` si no es una viva
    /// (terminó o es transitoria síncrona: sin stdin retenido). Devuelve los
    /// bytes aceptados. Por defecto: no soportado.
    async fn escribir(&self, id: &str, _datos: &[u8]) -> Result<usize> {
        Err(crate::error::Error::NoEncontrado(format!(
            "escribir no soportado por este runner (id {id})"
        )))
    }
    /// [219A-3] Transcript retenido para backfill (ver F2/lista para el
    /// ámbito). `NoEncontrado` si el runner ya no retiene ese id.
    /// Por defecto: no soportado.
    async fn salida(&self, id: &str) -> Result<TranscriptConsola> {
        Err(crate::error::Error::NoEncontrado(format!(
            "salida no soportada por este runner (id {id})"
        )))
    }
    /// [219A-4] Abre una consola PROPIA del operador (shell del SO, SIN
    /// jaula: la jaula protege del modelo; el operador en loopback + sesión
    /// es otro nivel de confianza). `comando=None` = shell por defecto del
    /// SO. Devuelve el id de ejecución. Por defecto: no soportado.
    async fn ejecutar_propia(&self, _comando: Option<&str>) -> Result<String> {
        Err(crate::error::Error::NoEncontrado(
            "consola propia no soportada por este runner".to_string(),
        ))
    }
}

// ---------------------------------------------------------------------------
// Proveedor LLM (puerto del runtime y de las tools)
// ---------------------------------------------------------------------------

/// Configuración efectiva de una llamada de chat (modelo + parámetros).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub system: String,
    pub mensajes: Vec<ChatMensaje>,
    pub modelo: String,
    pub temperatura: Option<f32>,
    pub max_tokens: Option<u32>,
    /// Identificador de sesión para el limiter del proveedor (si aplica).
    pub sesion_id: Option<String>,
    #[serde(default)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// Mensaje de chat en el formato neutral del núcleo.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMensaje {
    pub rol: String, // "system" | "user" | "assistant" | "tool"
    pub contenido: String,
}

/// Estadísticas de uso devueltas por el proveedor.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Uso {
    pub prompt_tokens: Option<u32>,
    pub completion_tokens: Option<u32>,
    pub total_tokens: Option<u32>,
}

/// Puerto de proveedor LLM: streaming de tokens sobre un canal tokio.
/// El consumidor (task) implementa este puerto con su proxy de proveedores;
/// el núcleo consume el stream sin saber qué proveedor es.
#[async_trait]
pub trait ProviderPort: Send + Sync {
    async fn chat_stream(&self, request: ChatRequest) -> Result<TokenStream>;
}

// ---------------------------------------------------------------------------
// Navegador interno (puerto de la tool `navegador_reflejo`, 069A-1 F5)
// ---------------------------------------------------------------------------

/// Puerto de navegador interno WebView2 child. El consumidor (desktop Tauri)
/// implementa estas caras para que la tool del agente pueda navegar, capturar
/// y manipular la webview hija. `None` en el runtime → la tool no se registra
/// (fail-closed: el modelo ni la ve si no hay navegador disponible).
///
/// [139A-8 F4/S5] Segregado por familias (ISP): ciclo de vida, captura,
/// script y automatización DOM son traits propios y [`NavegadorPort`] es solo
/// el compuesto. Cada operación de la tool pide únicamente la cara que usa.
#[async_trait]
pub trait NavegadorBase: Send + Sync {
    /// Abre el navegador en una URL.
    async fn abrir(&self, url: &str) -> Result<()>;
    /// Navega a una URL.
    async fn navegar(&self, url: &str) -> Result<()>;
    /// Cierra el navegador.
    async fn cerrar(&self) -> Result<()>;
}

#[async_trait]
pub trait Capturable: Send + Sync {
    /// Captura la webview y devuelve PNG en Base64.
    async fn capturar(&self) -> Result<String>;
    /// Toma un snapshot parcial (método específico CDP).
    async fn snapshot(&self, selector: &str) -> Result<String>;
}

#[async_trait]
pub trait Scriptable: Send + Sync {
    /// Ejecuta JavaScript en la webview.
    async fn js(&self, codigo: &str) -> Result<String>;
    /// Invoca un método CDP.
    async fn cdp(&self, metodo: &str, parametros: &str) -> Result<String>;
}

#[async_trait]
pub trait Automatizable: Send + Sync {
    /// Hace click en el primer elemento que coincida con el selector CSS.
    async fn click(&self, selector: &str) -> Result<()>;
    /// Rellena un campo de formulario.
    async fn rellenar(&self, selector: &str, valor: &str) -> Result<()>;
}

/// Compuesto de las caras del navegador: existe para que los consumidores
/// que necesitan **todo** (runtime, sesión, tool `navegador_reflejo`) sigan
/// nombrando un solo tipo (`Arc<dyn NavegadorPort>`) mientras cada
/// implementación declara las caras por separado.
pub trait NavegadorPort: NavegadorBase + Capturable + Scriptable + Automatizable {}

/// Eventos que puede emitir un proveedor durante el streaming.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum EventoTurno {
    Token { texto: String },
    Usage { uso: Uso },
    Fin { motivo: String },
}
