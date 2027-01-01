//! [V69] Lote paralelo real: las tools de solo lectura de un tramo del lote
//! corren a la vez y el estado del turno se actualiza después en el orden
//! original. Un `file_read` × N del mismo mensaje deja de pagar N latencias en
//! serie y el historial conserva el orden de las `tool_calls` (contrato OpenAI).

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::llm::{AiMessage, AiToolCall};

use super::EstadoTurno;
use crate::nucleo::runtime::{decidir_permiso, AgentRuntime, VerdictoPermiso};

/// Tools de solo lectura que pueden correr en paralelo dentro de un lote.
/// Allowlist explícita: sin efectos, sin estado mutable compartido y sin
/// subprocesos propios (`comando` queda fuera a propósito).
const TOOLS_PARALELAS: &[&str] = &[
    "file_read",
    "file_search",
    "content_search",
    "repo_map",
    "comando_lista",
    "comando_status",
    "web_search",
    "web_fetch",
];

/// Resultado de una tool del tramo ya ejecutada: éxito y el texto que ve el
/// modelo (mismo formato que el mensaje `tool` del historial).
pub(super) type ResultadoTool = (bool, String);

impl AgentRuntime {
    /// ¿Esta tool puede sumarse al tramo paralelo? Solo allowlist, sin hooks
    /// configurados (un hook externo podría depender del orden) y con veredicto
    /// de permiso `Ejecutar` (un `ask`/`deny` se resuelve en serie).
    pub(super) fn es_tool_paralela(&self, estado: &EstadoTurno, call: &AiToolCall) -> bool {
        if !TOOLS_PARALELAS.contains(&call.nombre.as_str()) {
            return false;
        }
        let sin_hooks = {
            let guard = self.hooks.lock().unwrap_or_else(|p| p.into_inner());
            guard.hooks().is_empty()
        };
        if !sin_hooks {
            return false;
        }
        let permiso = self.registry.permiso_para_llamada(
            &call.nombre,
            &call.argumentos,
            &self.modo_efectivo(),
        );
        decidir_permiso(permiso, estado.denegadas_en_turno.contains(&call.nombre))
            == VerdictoPermiso::Ejecutar
    }

    /// Fin (exclusivo) del tramo paralelo que empieza en `desde`: 0 o 1 calls
    /// significa que no hay tramo que paralelizar.
    pub(super) fn fin_tramo_paralelo(
        &self,
        estado: &EstadoTurno,
        calls: &[AiToolCall],
        desde: usize,
    ) -> usize {
        let mut fin = desde;
        while fin < calls.len() && self.es_tool_paralela(estado, &calls[fin]) {
            fin += 1;
        }
        fin
    }

    /// Ejecuta a la vez el tramo `calls` (≥2 tools de solo lectura) y fusiona
    /// en orden: `ToolStart` de cada una antes de lanzarlas, luego `ToolResult`
    /// y los mensajes assistant/tool en el orden original. `None` = la
    /// conexión se cerró antes de fusionar (el turno corta).
    pub(super) async fn procesar_tramo_paralelo(
        &self,
        estado: &mut EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        calls: &[AiToolCall],
        tx: &Sender<AgenteEvento>,
    ) -> Result<Option<Vec<ResultadoTool>>> {
        for call in calls {
            let _ = tx
                .send(AgenteEvento::ToolStart {
                    tool: call.nombre.clone(),
                    argumentos: call.argumentos.clone(),
                })
                .await;
        }
        let conversacion_id = estado.sesion_llm;
        let timeout = self.turno_config.timeout_tool;
        let t0 = std::time::Instant::now();
        self.tool_en_curso
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let futuros = calls.iter().map(|call| {
            let fut = self.ejecutar_tool(user_id, turno_id, conversacion_id, call, tx);
            async move { tokio::time::timeout(timeout, fut).await }
        });
        let resultados = futures_util::future::join_all(futuros).await;
        self.tool_en_curso
            .store(false, std::sync::atomic::Ordering::Relaxed);
        if tx.is_closed() {
            return Ok(None);
        }
        let mut salida = Vec::with_capacity(calls.len());
        for (call, resultado) in calls.iter().zip(resultados) {
            let duracion_ms = t0.elapsed().as_millis() as u64;
            salida.push(
                self.fusionar_resultado(estado, call, resultado, duracion_ms, tx)
                    .await,
            );
        }
        Ok(Some(salida))
    }

    /// Fusiona el resultado de una tool del tramo paralelo: telemetría,
    /// `ToolResult`, `evento_extra` y el par assistant/tool en el historial.
    async fn fusionar_resultado(
        &self,
        estado: &mut EstadoTurno,
        call: &AiToolCall,
        resultado: std::result::Result<
            Result<crate::tool::AgentToolResult>,
            tokio::time::error::Elapsed,
        >,
        duracion_ms: u64,
        tx: &Sender<AgenteEvento>,
    ) -> ResultadoTool {
        let (ok, contenido, resumen, diff, evento_extra, consola_id) = match resultado {
            Ok(Ok(r)) => (r.ok, r.contenido, r.resumen, r.diff, r.evento_extra, r.consola_id),
            Ok(Err(error)) => (
                false,
                format!("Error: {error}"),
                "error".to_string(),
                None,
                None,
                None,
            ),
            Err(_) => (
                false,
                format!(
                    "Timeout: la tool '{}' tardó más de {}s",
                    call.nombre,
                    self.turno_config.timeout_tool.as_secs()
                ),
                "error".to_string(),
                None,
                None,
                None,
            ),
        };
        estado.tools_ejecutadas += 1;
        self.telemetria().registrar_uso(&call.nombre, ok, duracion_ms);
        let _ = tx
            .send(AgenteEvento::ToolResult {
                tool: call.nombre.clone(),
                ok,
                resumen,
                diff,
                consola_id,
                salida: crate::tool::recortar_salida(&contenido),
            })
            .await;
        if let Some(ev) = &evento_extra {
            let _ = tx.send(ev.clone()).await;
        }
        let mensaje = format!(
            "[resultado de {}{}]\n{contenido}",
            call.nombre,
            if ok { "" } else { " (ERROR)" }
        );
        estado.mensajes.push(AiMessage {
            role: "assistant".into(),
            content: serde_json::Value::Null,
            tool_calls: Some(vec![AiToolCall {
                id: call.id.clone(),
                nombre: call.nombre.clone(),
                argumentos: call.argumentos.clone(),
            }]),
            tool_call_id: None,
            reasoning_content: estado.razonamiento_actual.clone(),
        });
        estado.mensajes.push(AiMessage {
            role: "tool".into(),
            content: serde_json::Value::String(mensaje.clone()),
            tool_calls: None,
            tool_call_id: Some(call.id.clone()),
            reasoning_content: None,
        });
        (ok, mensaje)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::herramientas::registro::AgentToolRegistry;
    use crate::nucleo::runtime::construccion::{PuertosHarness, TurnoConfig};
    use crate::nucleo::memoria::soporte::TiendaPrueba;
    use crate::llm::{LlavesProveedor, LlmProviderService};
    use crate::tool::{AgentTool, AgentToolContext, AgentToolResult};
    use async_trait::async_trait;
    use serde_json::json;
    use std::sync::Arc;
    use std::time::Duration;

    /// Tool de lectura falsa que tarda `RETARDO` en responder y anota cuándo
    /// empezó cada llamada: con dos en paralelo los inicios caen juntos.
    struct ToolLenta {
        inicios: Arc<std::sync::Mutex<Vec<std::time::Instant>>>,
    }

    #[async_trait]
    impl AgentTool for ToolLenta {
        fn id(&self) -> &str {
            "file_read"
        }
        fn descripcion(&self) -> &str {
            "lectura lenta de prueba"
        }
        fn schema(&self) -> serde_json::Value {
            json!({"type": "object", "properties": {"ruta": {"type": "string"}}, "required": ["ruta"]})
        }
        async fn ejecutar(
            &self,
            _ctx: &AgentToolContext<'_>,
            argumentos: serde_json::Value,
        ) -> Result<AgentToolResult> {
            self.inicios
                .lock()
                .unwrap()
                .push(std::time::Instant::now());
            tokio::time::sleep(Duration::from_millis(150)).await;
            Ok(AgentToolResult::ok(
                format!("contenido de {}", argumentos["ruta"].as_str().unwrap_or("")),
                "lectura de prueba",
            ))
        }
    }

    fn runtime_con_tool_lenta(
        inicios: Arc<std::sync::Mutex<Vec<std::time::Instant>>>,
    ) -> AgentRuntime {
        let mut registry = AgentToolRegistry::new();
        registry.registrar(Box::new(ToolLenta { inicios }));
        AgentRuntime::nuevo(
            registry,
            PuertosHarness {
                persistencia: Arc::new(TiendaPrueba::default()),
                llm: Arc::new(LlmProviderService::new(LlavesProveedor::from_env())),
                web_search: None,
                web_fetch: None,
                dominio: None,
                ejecutor_comando: None,
                programador_tareas: None,
                navegador: None,
            },
            TurnoConfig::default(),
        )
    }

    fn call(id: &str, ruta: &str) -> AiToolCall {
        AiToolCall {
            id: id.into(),
            nombre: "file_read".into(),
            argumentos: json!({"ruta": ruta}),
        }
    }

    #[tokio::test]
    async fn v69_dos_lecturas_del_mismo_lote_corren_en_paralelo() {
        let inicios = Arc::new(std::sync::Mutex::new(Vec::new()));
        let runtime = runtime_con_tool_lenta(Arc::clone(&inicios));
        let mut estado = EstadoTurno::nuevo("sistema".into(), vec![], "peticion".into(), Uuid::nil());
        let calls = vec![call("1", "a.txt"), call("2", "b.txt"), call("3", "c.txt")];
        let (tx, mut rx) = tokio::sync::mpsc::channel(64);
        let t0 = std::time::Instant::now();
        let paso = runtime
            .procesar_lote_tools(&mut estado, Uuid::nil(), Uuid::nil(), &calls, &tx)
            .await
            .expect("lote");
        let dt = t0.elapsed();
        assert!(matches!(paso, super::super::PasoIteracion::ProcesarTools));
        // Tres lecturas de 150 ms en serie serían ≥450 ms; en paralelo caben en ~150-300 ms.
        assert!(dt < Duration::from_millis(400), "tardó {dt:?}: no corrió en paralelo");
        let inicios = inicios.lock().unwrap();
        assert_eq!(inicios.len(), 3);
        assert!(
            inicios[2].duration_since(inicios[0]) < Duration::from_millis(100),
            "los inicios no cayeron juntos"
        );
        // El historial conserva el orden de las tool_calls y cada resultado va con su id.
        let tools: Vec<_> = estado
            .mensajes
            .iter()
            .filter(|m| m.role == "tool")
            .map(|m| (m.tool_call_id.clone().unwrap_or_default(), m.content.as_str().unwrap_or("").to_string()))
            .collect();
        assert_eq!(tools.len(), 3);
        assert_eq!(tools[0].0, "1");
        assert!(tools[0].1.contains("contenido de a.txt"), "{}", tools[0].1);
        assert_eq!(tools[2].0, "3");
        assert!(tools[2].1.contains("contenido de c.txt"), "{}", tools[2].1);
        // Y los ToolResult salen en el mismo orden.
        let mut resultados = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let AgenteEvento::ToolResult { tool, .. } = ev {
                resultados.push(tool);
            }
        }
        assert_eq!(resultados, vec!["file_read", "file_read", "file_read"]);
    }

    #[tokio::test]
    async fn v69_tool_con_efecto_no_entra_al_tramo_paralelo() {
        let inicios = Arc::new(std::sync::Mutex::new(Vec::new()));
        let runtime = runtime_con_tool_lenta(inicios);
        let estado = EstadoTurno::nuevo("sistema".into(), vec![], "peticion".into(), Uuid::nil());
        let mut write = call("1", "a.txt");
        write.nombre = "file_write".into();
        let calls = vec![write, call("2", "b.txt")];
        // La primera no es paralela: el tramo empieza en la segunda y no llega a 2.
        assert_eq!(runtime.fin_tramo_paralelo(&estado, &calls, 0), 0);
        assert_eq!(runtime.fin_tramo_paralelo(&estado, &calls, 1), 2);
        // Una tool con permiso denegado en la conversación tampoco se paraleliza.
        runtime
            .registry
            .establecer_permiso("file_read", Some(crate::permiso::Permiso::Deny));
        assert_eq!(runtime.fin_tramo_paralelo(&estado, &calls, 1), 1);
    }
}
