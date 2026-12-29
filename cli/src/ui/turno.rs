//! [318A-17 B3-F5] Maquinaria de turno compartida entre el REPL lineal
//! (`chat`) y la TUI (`chat --tui`): conversión del historial persistido,
//! ejecución de un turno sobre el contrato `AgenteEvento` y resultado
//! tipado. Extraída de `chat.rs` para que ambas superficies tengan una sola
//! fuente sin duplicar el bucle ni el observador de eventos.
//!
//! Es un cliente más sobre la API del núcleo: no toca el runtime.

use std::sync::Arc;

use uuid::Uuid;

use glory_harness_core::evento::AgenteEvento;
use glory_harness_core::llm::AiMessage;
use glory_harness_core::ports::MensajePersistido;
use glory_harness_core::runtime::{AgentRuntime, PeticionTurno};

use crate::ui::exportar::HerramientaEjecutada;

/// Convierte los mensajes persistidos de una conversación en el historial que
/// el runtime espera (`AiMessage`). Es la fuente entre turnos del chat: el
/// agente recuerda el hilo porque cada turno recibe todo lo anterior.
/// Compartido con la TUI y la app de escritorio: misma fuente, otra UI.
/// [129A-1] Las filas `rol = "reasoning"` son solo UI (summary del
/// pensamiento): se filtran aquí para que nunca viajen al proveedor como rol
/// inválido; el front las repinta desde la carga (`pintarHistorial`).
pub fn historial_desde_persistencia(mensajes: Vec<MensajePersistido>) -> Vec<AiMessage> {
    mensajes
        .into_iter()
        .filter(|m| m.rol == "user" || m.rol == "assistant")
        .map(|m| AiMessage::texto(&m.rol, m.contenido))
        .collect()
}

/// Resultado de un turno de chat: texto del asistente + tools ejecutadas.
/// Compartido entre el REPL lineal y la TUI (`chat --tui`). Los errores se
/// muestran en vivo por el callback de eventos, no se acumulan aquí.
pub struct TurnoResultado {
    pub texto: String,
    pub tools: Vec<String>,
    /// [318A-17 B3-F5] Resultados de las herramientas del turno (eventos
    /// `ToolResult`), para la transcripción que alimenta `/export`.
    pub herramientas: Vec<HerramientaEjecutada>,
    /// Uso acumulado del turno (tokens y llamadas al LLM), para que el REPL
    /// muestre el coste de cada turno como `run`.
    pub uso: UsoTurno,
    /// El turno se interrumpió por la señal de cancelación (`Esc` en la TUI):
    /// el texto puede ser parcial y no se sincroniza memoria.
    pub cancelado: bool,
}

/// Ejecuta un turno sobre la conversación y consume el contrato `AgenteEvento`
/// con un callback por evento (cada UI decide cómo pintarlo: el REPL imprime
/// en vivo; la TUI lo acumula en sus paneles). El runtime persiste ambos
/// mensajes vía puerto; aquí solo se recolecta el resultado. Un fallo se
/// devuelve como `Err` y no acaba la sesión: el llamador puede reintentar.
pub async fn procesar_turno(
    runtime: Arc<AgentRuntime>,
    user_id: Uuid,
    conversacion_id: Uuid,
    historial: Vec<AiMessage>,
    texto: String,
    on_evento: impl FnMut(AgenteEvento),
) -> Result<TurnoResultado, String> {
    procesar_turno_con_cancelacion(
        runtime,
        user_id,
        conversacion_id,
        historial,
        texto,
        None,
        None,
        on_evento,
    )
    .await
}

/// Igual que `procesar_turno` pero con una señal de cancelación (`Esc` en la
/// TUI): si llega un mensaje por `cancelar` (o el canal se cierra) durante el
/// turno, se suelta el receptor de eventos — el runtime corta el stream y no
/// sigue iterando — y se espera a que el turno termine ordenadamente. El
/// resultado lleva `cancelado: true`.
pub async fn procesar_turno_cancelable(
    runtime: Arc<AgentRuntime>,
    user_id: Uuid,
    conversacion_id: Uuid,
    historial: Vec<AiMessage>,
    texto: String,
    cancelar: &mut tokio::sync::mpsc::Receiver<()>,
    on_evento: impl FnMut(AgenteEvento),
) -> Result<TurnoResultado, String> {
    procesar_turno_cancelable_con_modo(
        runtime,
        user_id,
        conversacion_id,
        historial,
        texto,
        None,
        cancelar,
        on_evento,
    )
    .await
}

/// [V63] Igual que `procesar_turno_cancelable` con un modo explícito para el
/// turno (`/modo` y `Tab` de la TUI cambian el modo de la sesión sin
/// reconstruir el runtime). `None` = modo configurado del runtime; el override
/// dura solo este turno (`PeticionTurno::modo_forzado`), así que el consumidor
/// lo pasa en cada turno con el modo vigente de la sesión.
#[allow(clippy::too_many_arguments)]
pub async fn procesar_turno_cancelable_con_modo(
    runtime: Arc<AgentRuntime>,
    user_id: Uuid,
    conversacion_id: Uuid,
    historial: Vec<AiMessage>,
    texto: String,
    modo: Option<&str>,
    cancelar: &mut tokio::sync::mpsc::Receiver<()>,
    on_evento: impl FnMut(AgenteEvento),
) -> Result<TurnoResultado, String> {
    procesar_turno_con_cancelacion(
        runtime,
        user_id,
        conversacion_id,
        historial,
        texto,
        modo,
        Some(cancelar),
        on_evento,
    )
    .await
}

// Interna: arrastra los mismos 8 parámetros que la variante pública.
#[allow(clippy::too_many_arguments)]
async fn procesar_turno_con_cancelacion(
    runtime: Arc<AgentRuntime>,
    user_id: Uuid,
    conversacion_id: Uuid,
    historial: Vec<AiMessage>,
    texto: String,
    modo: Option<&str>,
    mut cancelar: Option<&mut tokio::sync::mpsc::Receiver<()>>,
    mut on_evento: impl FnMut(AgenteEvento),
) -> Result<TurnoResultado, String> {
    // Persiste la petición completa del usuario antes del turno (el resumen
    // del turno solo guarda 500 caracteres). Si el historial ya termina con
    // el mismo mensaje de usuario (reenvío tras aprobación), no duplica.
    let ya_persistido = historial
        .last()
        .is_some_and(|m| m.role == "user" && m.content.as_str() == Some(texto.as_str()));
    if !ya_persistido {
        runtime
            .persistir_mensaje_usuario(conversacion_id, &texto)
            .await
            .map_err(|e| format!("no se pudo persistir el mensaje del usuario: {e}"))?;
    }

    let turno_id = Uuid::new_v4();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<AgenteEvento>(64);
    let modo_forzado = modo.map(str::to_owned);
    let handle = tokio::spawn({
        let runtime = Arc::clone(&runtime);
        async move {
            let peticion = PeticionTurno {
                user_id,
                turno_id,
                conversacion_id,
                historial,
                mensaje_usuario: texto,
                modo_forzado: modo_forzado.as_deref(),
            };
            runtime.ejecutar_turno_con_modo(peticion, &tx).await
        }
    });

    let mut texto_respuesta = String::new();
    let mut tools = Vec::new();
    let mut herramientas = Vec::new();
    let mut uso = UsoTurno::default();
    let mut cancelado = false;
    loop {
        let (evento, cancelado_ahora) = siguiente_evento(&mut rx, cancelar.as_deref_mut()).await;
        if cancelado_ahora {
            cancelado = true;
        }
        let Some(evento) = evento else { break };
        let es_done = matches!(&evento, AgenteEvento::Done { .. });
        match &evento {
            AgenteEvento::Token { texto: t } => texto_respuesta.push_str(t),
            AgenteEvento::ToolStart { tool, .. } => tools.push(tool.clone()),
            /* Solo los Usage por llamada al LLM traen `provider`; el cierre
             * del turno y la compactación emiten 0/0. */
            AgenteEvento::Usage {
                tokens_prompt,
                tokens_complecion,
                provider,
                ..
            } if provider.is_some() => uso.sumar(*tokens_prompt, *tokens_complecion),
            AgenteEvento::UsageCache { tokens_cache } => uso.sumar_cache(*tokens_cache),
            /* [318A-17 B3-F5] Captura de eventos del turno para `/export`:
             * cada tool cerrada entra con su estado (ok/error), resumen y
             * diff opcional, igual que verá el Markdown. */
            AgenteEvento::ToolResult {
                tool,
                ok,
                resumen,
                diff,
                ..
            } => herramientas.push(HerramientaEjecutada {
                tool: tool.clone(),
                ok: *ok,
                resumen: resumen.clone(),
                diff: diff.clone(),
            }),
            _ => {}
        }
        if es_done {
            break;
        }
        on_evento(evento);
    }
    if cancelado {
        /* Soltar el receptor: `tx.is_closed()` corta el stream en curso y el
         * bucle del runtime sale en la siguiente iteración. */
        drop(rx);
    }

    match handle.await {
        Ok(Ok(())) => Ok(TurnoResultado {
            texto: texto_respuesta,
            tools,
            herramientas,
            uso,
            cancelado,
        }),
        /* [V60] La cancelación suave corta el stream con `Error::Cancelado`
         * (`on_token` devolvió false al soltar el receptor): es el final
         * esperado de un turno interrumpido por Esc, no un fallo. */
        Ok(Err(glory_harness_core::HarnessError::Cancelado)) => Ok(TurnoResultado {
            texto: texto_respuesta,
            tools,
            herramientas,
            uso,
            cancelado: true,
        }),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(format!("el turno abortó con pánico: {err}")),
    }
}

/// Espera el siguiente evento del turno o la señal de cancelación. Devuelve
/// `(evento, cancelado)`: `(None, true)` = cancelado por el usuario;
/// `(None, false)` = el runtime cerró el canal (turno terminado).
async fn siguiente_evento(
    rx: &mut tokio::sync::mpsc::Receiver<AgenteEvento>,
    cancelar: Option<&mut tokio::sync::mpsc::Receiver<()>>,
) -> (Option<AgenteEvento>, bool) {
    match cancelar {
        Some(c) => {
            tokio::select! {
                ev = rx.recv() => (ev, false),
                _ = c.recv() => (None, true),
            }
        }
        None => (rx.recv().await, false),
    }
}

/// Uso acumulado de un turno: tokens de prompt/completación, tokens de prompt
/// servidos desde la caché del proveedor y llamadas al LLM.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsoTurno {
    pub tokens_prompt: u32,
    pub tokens_complecion: u32,
    pub tokens_cache: u32,
    pub llamadas: u32,
}

impl UsoTurno {
    /// Suma un evento `Usage` (un turno con N tools emite N eventos).
    pub fn sumar(&mut self, tokens_prompt: u32, tokens_complecion: u32) {
        self.tokens_prompt = self.tokens_prompt.saturating_add(tokens_prompt);
        self.tokens_complecion = self.tokens_complecion.saturating_add(tokens_complecion);
        self.llamadas = self.llamadas.saturating_add(1);
    }

    /// Suma los tokens de prompt servidos desde la caché del proveedor.
    pub fn sumar_cache(&mut self, tokens_cache: u32) {
        self.tokens_cache = self.tokens_cache.saturating_add(tokens_cache);
    }

    /// Fracción del prompt servido desde la caché (0.0 si no hay prompt).
    pub fn cache_ratio(&self) -> f64 {
        if self.tokens_prompt == 0 {
            return 0.0;
        }
        f64::from(self.tokens_cache) / f64::from(self.tokens_prompt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn historial_preserva_orden_y_roles() {
        let ahora = Utc::now();
        let conv = Uuid::new_v4();
        let mensajes = vec![
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "user".into(),
                contenido: "primero".into(),
                creado_en: ahora,
            },
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "assistant".into(),
                contenido: "respuesta".into(),
                creado_en: ahora,
            },
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "user".into(),
                contenido: "segundo".into(),
                creado_en: ahora,
            },
        ];
        let historial = historial_desde_persistencia(mensajes);
        assert_eq!(historial.len(), 3);
        assert_eq!(historial[0].role, "user");
        assert_eq!(
            historial[0].content,
            serde_json::Value::String("primero".into())
        );
        assert_eq!(historial[1].role, "assistant");
        assert_eq!(
            historial[1].content,
            serde_json::Value::String("respuesta".into())
        );
        assert_eq!(
            historial[2].content,
            serde_json::Value::String("segundo".into())
        );
    }

    #[test]
    fn historial_vacio_es_vacio() {
        assert!(historial_desde_persistencia(vec![]).is_empty());
    }

    /// [129A-1] Las filas `reasoning` son solo UI: nunca viajan al proveedor.
    #[test]
    fn historial_omite_filas_de_razonamiento() {
        let ahora = Utc::now();
        let conv = Uuid::new_v4();
        let mensajes = vec![
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "user".into(),
                contenido: "hola".into(),
                creado_en: ahora,
            },
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "reasoning".into(),
                contenido: "pienso en voz alta".into(),
                creado_en: ahora,
            },
            MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id: conv,
                rol: "assistant".into(),
                contenido: "respuesta".into(),
                creado_en: ahora,
            },
        ];
        let historial = historial_desde_persistencia(mensajes);
        assert_eq!(historial.len(), 2);
        assert_eq!(historial[0].role, "user");
        assert_eq!(historial[1].role, "assistant");
    }
}

#[cfg(test)]
mod pruebas_uso {
    use super::*;

    #[test]
    fn uso_turno_suma_eventos_parciales() {
        let mut uso = UsoTurno::default();
        uso.sumar(100, 20);
        uso.sumar(150, 30);
        uso.sumar_cache(80);
        uso.sumar_cache(70);
        assert_eq!(uso.tokens_prompt, 250);
        assert_eq!(uso.tokens_complecion, 50);
        assert_eq!(uso.tokens_cache, 150);
        assert_eq!(uso.llamadas, 2);
        assert!((uso.cache_ratio() - 0.6).abs() < 1e-9);
    }

    #[test]
    fn cache_ratio_sin_prompt_es_cero() {
        assert_eq!(UsoTurno::default().cache_ratio(), 0.0);
    }
}

/// Salida de `run --json`: un objeto JSON con texto, tools, ok y uso.
pub fn salida_json(salida: &crate::run::SalidaTurno) -> String {
    serde_json::json!({
        "texto": &salida.texto,
        "tools": &salida.tools,
        "ok": salida.ok,
        "reintentos_sin_edicion": salida.reintentos_sin_edicion,
        "sentinela_bloqueos": salida.sentinela_bloqueos,
        "sentinela_hallazgos": salida.sentinela_hallazgos,
        "sentinela_resueltos": salida.sentinela_resueltos,
        "uso": {
            "tokens_prompt": salida.uso.tokens_prompt,
            "tokens_complecion": salida.uso.tokens_complecion,
            "tokens_cache": salida.uso.tokens_cache,
            "cache_ratio": (salida.uso.cache_ratio() * 10_000.0).round() / 10_000.0,
            "llamadas": salida.uso.llamadas,
        }
    })
    .to_string()
}

#[cfg(test)]
mod pruebas_json {
    use super::*;

    #[test]
    fn salida_json_incluye_texto_tools_y_uso() {
        let salida = crate::run::SalidaTurno {
            texto: "hola".into(),
            tools: vec!["file_read".into()],
            ok: true,
            reintentos_sin_edicion: 1,
            sentinela_bloqueos: 0,
            sentinela_hallazgos: 2,
            sentinela_resueltos: 1,
            uso: UsoTurno {
                tokens_prompt: 10,
                tokens_complecion: 2,
                tokens_cache: 5,
                llamadas: 1,
            },
        };
        let v: serde_json::Value = serde_json::from_str(&salida_json(&salida)).unwrap();
        assert_eq!(v["texto"], "hola");
        assert_eq!(v["tools"][0], "file_read");
        assert_eq!(v["uso"]["tokens_prompt"], 10);
        assert_eq!(v["uso"]["tokens_cache"], 5);
        assert_eq!(v["uso"]["cache_ratio"], 0.5);
        assert_eq!(v["uso"]["llamadas"], 1);
        assert_eq!(v["reintentos_sin_edicion"], 1);
        assert_eq!(v["sentinela_bloqueos"], 0);
        assert_eq!(v["sentinela_hallazgos"], 2);
        assert_eq!(v["sentinela_resueltos"], 1);
    }
}
