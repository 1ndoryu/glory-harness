/* [03-09-2026] Tool de plan visible del núcleo (`ListaTodo`, plan 318A-15, F5):
 * lista de pasos para turnos de varios pasos (paridad con el plan visible de opencode).
 *
 * Estado: `ListaTodo` vive en una store compartida por runtime
 * (`TodoCompartida = Arc<tokio::sync::Mutex<ListaTodo>>`) que el registro
 * guarda y el runtime inyecta en el contexto de cada ejecución (mismo patrón
 * que el sandbox de archivos). El resultado de cada acción devuelve el plan
 * actualizado completo, así el siguiente turno del loop lo ve en contexto.
 *
 * Agnóstica al consumidor: no toca persistencia (el plan es efímero del
 * runtime/conversación, no se escribe en BD en v1).
 *
 * [109A-5 F2] El plan gana el estado `en_curso` y una vista serializable
 * (`TareaVisible`) para que el runtime lo emita como evento `TareasActualizadas`
 * y la UI lo pinte en vivo. La lista sigue siendo UNA por runtime, así que
 * sobrevive entre turnos de la misma conversación (resume) y desaparece al
 * cerrar la meta (`AgentRuntime::olvidar_tareas`).
 *
 * [109A-5 F4] El plan gana el BLOQUEO declarado (`bloquear`/`desbloquear`) con
 * su motivo y el contador de turnos cerrados con ese mismo motivo. El contador
 * vive aquí, y no en la meta durable, porque el motivo es estado efímero del
 * runtime: si el plan muere al reiniciar, contar turnos huérfanos no
 * significaría nada. Lo suma el runtime (una vez por turno cerrado), no la
 * tool: dos declaraciones en el mismo turno no deben contar doble. */

use crate::contrato::evento::{EstadoTareaVisible, TareaVisible};

use crate::error::{Error, Result};
use crate::tool::{AgentTool, AgentToolContext, AgentToolRegistry, AgentToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::Mutex;

/// Estado de un ítem del plan visible.
///
/// [109A-5 F2] Tres estados (paridad `normalizeRuntimeTaskStatus`: pendiente /
/// en curso / completada). `Pendiente` es el estado inicial de cada ítem nuevo;
/// no hay estado "cancelado" porque un paso descartado se actualiza o se queda
/// en pendiente, sin inventar un cuarto valor que la UI tendría que aprender.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoTodo {
    Pendiente,
    EnCurso,
    Completada,
}

impl EstadoTodo {
    /// Marca textual del estado. Contrato visible: la usa `a_texto` (lo que ve
    /// el modelo) y la UI replica las MISMAS marcas, así que un cambio aquí es
    /// un cambio de contrato para los dos.
    #[must_use]
    pub fn marca(&self) -> &'static str {
        match self {
            EstadoTodo::Pendiente => "[ ]",
            EstadoTodo::EnCurso => "[/]",
            EstadoTodo::Completada => "[x]",
        }
    }

    /// ¿El ítem está cerrado? (para validaciones y tests de consumidores).
    #[must_use]
    pub fn completada(&self) -> bool {
        matches!(self, EstadoTodo::Completada)
    }
}

/// Motivo máximo aceptado en un bloqueo declarado. Acotado porque el motivo
/// viaja al contexto del modelo en cada turno posterior y al aviso de la UI.
pub const MAX_MOTIVO_BLOQUEO: usize = 300;

/// [109A-5 F4] Bloqueo declarado por el agente sobre el plan actual.
///
/// `turnos` es el número de turnos CERRADOS con este mismo motivo vigente; el
/// consumidor pausa la meta al llegar al umbral (decisión del servicio, que es
/// quien tiene el reloj). Repetir el mismo motivo no reinicia el contador: el
/// agente sigue atascado en lo mismo. Un motivo distinto sí lo reinicia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BloqueoPlan {
    pub motivo: String,
    pub turnos: u32,
}

/// Ítem del plan de la tarea.
#[derive(Debug, Clone)]
pub struct ItemTodo {
    /// ID estable dentro de la lista (1-based, asignado al crear).
    pub id: usize,
    pub texto: String,
    pub estado: EstadoTodo,
}

impl ItemTodo {
    /// Vista de contrato del ítem (la que viaja en `TareasActualizadas`).
    #[must_use]
    pub fn visible(&self) -> TareaVisible {
        TareaVisible {
            id: self.id as u32,
            texto: self.texto.clone(),
            estado: match self.estado {
                EstadoTodo::Pendiente => EstadoTareaVisible::Pendiente,
                EstadoTodo::EnCurso => EstadoTareaVisible::EnCurso,
                EstadoTodo::Completada => EstadoTareaVisible::Completada,
            },
        }
    }
}

/// Lista ordenada de ítems del plan (estado efímero del runtime).
#[derive(Debug, Clone, Default)]
pub struct ListaTodo {
    items: Vec<ItemTodo>,
    bloqueo: Option<BloqueoPlan>,
}

impl ListaTodo {
    #[must_use]
    pub fn nueva() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn items(&self) -> &[ItemTodo] {
        &self.items
    }

    /// [109A-5 F4] Bloqueo vigente, si el agente declaró que no puede avanzar.
    #[must_use]
    pub fn bloqueo(&self) -> Option<&BloqueoPlan> {
        self.bloqueo.as_ref()
    }

    /// [109A-5 F4] Declara el plan bloqueado con un motivo concreto.
    ///
    /// El motivo vacío se rechaza (un bloqueo sin causa no es información) y el
    /// excesivamente largo también: viaja al contexto de cada turno posterior y
    /// al aviso de la UI.
    pub fn bloquear(&mut self, motivo: &str) -> Result<()> {
        let motivo = motivo.trim();
        if motivo.is_empty() {
            return Err(Error::Argumentos(
                "todo: el motivo del bloqueo no puede estar vacío".into(),
            ));
        }
        if motivo.chars().count() > MAX_MOTIVO_BLOQUEO {
            return Err(Error::Argumentos(format!(
                "todo: el motivo del bloqueo supera los {MAX_MOTIVO_BLOQUEO} caracteres"
            )));
        }
        let turnos = match &self.bloqueo {
            Some(previo) if previo.motivo == motivo => previo.turnos,
            _ => 0,
        };
        self.bloqueo = Some(BloqueoPlan {
            motivo: motivo.to_string(),
            turnos,
        });
        Ok(())
    }

    /// [109A-5 F4] Levanta el bloqueo: el agente ya puede seguir.
    pub fn desbloquear(&mut self) {
        self.bloqueo = None;
    }

    /// [109A-5 F4] Suma un turno CERRADO con el bloqueo vigente. Lo llama el
    /// runtime una sola vez por turno; sin bloqueo declarado no hay nada que
    /// contar (y un turno que avanzó ya lo limpió con `avanza`).
    pub fn contar_turno_bloqueado(&mut self) {
        if let Some(bloqueo) = self.bloqueo.as_mut() {
            bloqueo.turnos = bloqueo.turnos.saturating_add(1);
        }
    }

    /// El plan avanzó (crear/actualizar/en_curso/completar): el bloqueo caduca.
    /// Sin esta limpieza, un agente que se desatasca sin llamar `desbloquear`
    /// seguiría contando turnos bloqueados y la meta se pausaría en falso.
    fn avanza(&mut self) {
        self.bloqueo = None;
    }

    /// Añade un ítem pendiente; devuelve su ID.
    pub fn crear(&mut self, texto: &str) -> usize {
        self.avanza();
        let texto = texto.trim();
        let id = self.items.len() + 1;
        self.items.push(ItemTodo {
            id,
            texto: texto.to_string(),
            estado: EstadoTodo::Pendiente,
        });
        id
    }

    /// Reemplaza el texto de un ítem existente.
    pub fn actualizar(&mut self, id: usize, texto: &str) -> Result<()> {
        let texto = texto.trim();
        if texto.is_empty() {
            return Err(Error::Argumentos(
                "todo: el texto nuevo no puede estar vacío".into(),
            ));
        }
        let item = self
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| Error::NoEncontrado(format!("todo: no existe el ítem {id}")))?;
        item.texto = texto.to_string();
        self.avanza();
        Ok(())
    }

    /// Marca un ítem como completado.
    pub fn completar(&mut self, id: usize) -> Result<()> {
        self.mutar_estado(id, EstadoTodo::Completada)
    }

    /// Marca un ítem como EN CURSO y devuelve a pendiente cualquier otro ítem
    /// que estuviera en curso.
    ///
    /// Invariante: como mucho un ítem en curso a la vez. Sin él, la UI puede
    /// mostrar dos pasos "en curso" simultáneos y el plan deja de ser un plan
    /// (paridad con la task-list de Synara, donde el estado es único).
    pub fn en_curso(&mut self, id: usize) -> Result<()> {
        self.mutar_estado(id, EstadoTodo::EnCurso)?;
        for item in &mut self.items {
            if item.id != id && item.estado == EstadoTodo::EnCurso {
                item.estado = EstadoTodo::Pendiente;
            }
        }
        Ok(())
    }

    /// Aplica un estado a un ítem existente (una sola búsqueda y un solo
    /// mensaje de error para las tres transiciones).
    fn mutar_estado(&mut self, id: usize, estado: EstadoTodo) -> Result<()> {
        let item = self
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or_else(|| Error::NoEncontrado(format!("todo: no existe el ítem {id}")))?;
        item.estado = estado;
        self.avanza();
        Ok(())
    }

    /// ¿La lista está vacía? (el runtime la usa para decidir si emitir el plan
    /// visible al arrancar un turno).
    #[must_use]
    pub fn vacia(&self) -> bool {
        self.items.is_empty()
    }

    /// Vista de contrato de la lista completa (evento `TareasActualizadas`).
    #[must_use]
    pub fn visibles(&self) -> Vec<TareaVisible> {
        self.items.iter().map(ItemTodo::visible).collect()
    }

    /// Vacía la lista (la meta se cerró: el plan ya no persigue nada).
    pub fn vaciar(&mut self) {
        self.items.clear();
        self.bloqueo = None;
    }

    /// Representación textual del plan para el contexto del modelo.
    ///
    /// [109A-5 F4] El bloqueo se incluye SIEMPRE que esté vigente, también con
    /// la lista vacía: es el dato que explica por qué el agente no avanza, y el
    /// modelo lo recibe en cada turno (no depende de que recuerde haberlo
    /// declarado).
    #[must_use]
    pub fn a_texto(&self) -> String {
        let mut texto = if self.items.is_empty() {
            "Plan actual: vacío (sin ítems).".to_string()
        } else {
            let lineas: Vec<String> = self
                .items
                .iter()
                .map(|item| format!("{}. {} {}", item.id, item.estado.marca(), item.texto))
                .collect();
            format!("Plan actual (tool todo):\n{}", lineas.join("\n"))
        };
        if let Some(bloqueo) = &self.bloqueo {
            texto.push_str(&format!(
                "\nBLOQUEADO (turno {} con este motivo): {}",
                bloqueo.turnos, bloqueo.motivo
            ));
        }
        texto
    }
}

/// Store compartida del plan: una por runtime (o por turno en consumidores que
/// construyen runtime por turno). El runtime atiende a varias conversaciones,
/// así que solo deja cargada aquí la de la conversación ACTIVA y guarda las
/// demás en `AgentRuntime::planes`: el plan nunca es global entre
/// conversaciones (ver `cargar_plan_de`).
pub type TodoCompartida = Arc<Mutex<ListaTodo>>;

/// Aplica una acción
/// `todo { crear|actualizar|en_curso|completar|bloquear|desbloquear }` sobre la
/// lista y devuelve el plan actualizado (se refleja así en el contexto del
/// modelo).
fn aplicar_todo(lista: &mut ListaTodo, argumentos: &Value) -> Result<String> {
    let accion = argumentos
        .get("accion")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            Error::Argumentos(
                "todo: accion requerida (crear|actualizar|en_curso|completar|bloquear|desbloquear)"
                    .into(),
            )
        })?;
    match accion {
        "crear" => {
            let texto = argumentos
                .get("texto")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::Argumentos("todo: texto requerido para crear".into()))?;
            if texto.trim().is_empty() {
                return Err(Error::Argumentos(
                    "todo: el texto no puede estar vacío".into(),
                ));
            }
            lista.crear(texto);
        }
        "actualizar" => {
            let id = argumentos
                .get("id")
                .and_then(Value::as_u64)
                .ok_or_else(|| Error::Argumentos("todo: id requerido para actualizar".into()))?
                as usize;
            let texto = argumentos
                .get("texto")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::Argumentos("todo: texto requerido para actualizar".into()))?;
            lista.actualizar(id, texto)?;
        }
        "completar" => {
            let id = argumentos
                .get("id")
                .and_then(Value::as_u64)
                .ok_or_else(|| Error::Argumentos("todo: id requerido para completar".into()))?
                as usize;
            lista.completar(id)?;
        }
        "en_curso" => {
            let id = argumentos
                .get("id")
                .and_then(Value::as_u64)
                .ok_or_else(|| Error::Argumentos("todo: id requerido para en_curso".into()))?
                as usize;
            lista.en_curso(id)?;
        }
        "bloquear" => {
            let motivo = argumentos
                .get("motivo")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::Argumentos("todo: motivo requerido para bloquear".into()))?;
            lista.bloquear(motivo)?;
        }
        "desbloquear" => lista.desbloquear(),
        otra => {
            return Err(Error::Argumentos(format!(
                "todo: accion desconocida '{otra}' \
(crear|actualizar|en_curso|completar|bloquear|desbloquear)"
            )));
        }
    }
    Ok(lista.a_texto())
}

fn schema_todo() -> Value {
    json!({
        "type": "object",
        "properties": {
            "accion": {
                "type": "string",
                "enum": ["crear", "actualizar", "en_curso", "completar", "bloquear", "desbloquear"],
                "description": "Operación: crear, actualizar, en_curso, completar, bloquear (exige motivo) o desbloquear"
            },
            "texto": {
                "type": "string",
                "description": "Texto del paso (crear/actualizar)"
            },
            "id": {
                "type": "integer",
                "description": "ID del ítem (actualizar/en_curso/completar)"
            },
            "motivo": {
                "type": "string",
                "description": "Causa concreta del bloqueo (bloquear); no vale 'difícil' ni 'incompleto'"
            }
        },
        "required": ["accion"]
    })
}

pub struct ToolTodo;

#[async_trait]
impl AgentTool for ToolTodo {
    fn id(&self) -> &'static str {
        "todo"
    }
    fn descripcion(&self) -> &'static str {
        r#"Plan visible de la tarea actual (lista de pasos).
FORMATO DE SALIDA: plan completo actualizado; 'ID. [ ] texto' pendiente, 'ID. [/] texto' en curso, 'ID. [x] texto' completada.
CUÁNDO USARLA: tareas de 2+ pasos o con meta activa; crea el plan antes de tocar archivos, marca 'en_curso' un solo paso y 'completar' al terminarlo.
BLOQUEO: 'bloquear' exige motivo concreto (dato, credencial o permiso que falta); 'difícil' no vale. 3 turnos pausa la meta; 'desbloquear' o avanzar lo levanta.
ERRORES: acción desconocida, texto o motivo vacíos o id inexistente."#
    }
    fn schema(&self) -> Value {
        schema_todo()
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let store = ctx
            .todo
            .clone()
            .ok_or_else(|| Error::Validacion("todo no está disponible en este runtime".into()))?;
        let mut lista = store.lock().await;
        let contenido = aplicar_todo(&mut lista, &argumentos)?;
        let accion = argumentos
            .get("accion")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let resumen = match lista.bloqueo() {
            Some(bloqueo) if accion == "bloquear" => format!(
                "todo: bloquear — plan bloqueado (turno {} de este motivo)",
                bloqueo.turnos
            ),
            _ => format!("todo: {accion} — {} ítems en el plan", lista.items().len()),
        };
        Ok(AgentToolResult::ok(contenido.clone(), resumen))
    }
}

/// Registra la store compartida + la tool `ListaTodo` en el registry. Siempre
/// disponible (agnóstica): el runtime la llama al construirse.
pub fn registrar_tool_todo(registry: &mut AgentToolRegistry) {
    registry.registrar_todo(Arc::new(Mutex::new(ListaTodo::nueva())));
    registry.registrar(Box::new(ToolTodo));
}

#[cfg(test)]
#[path = "tests_todo.rs"]
mod tests;
