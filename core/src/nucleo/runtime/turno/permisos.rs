//! [059A-S3] Flujo de permiso de una tool del lote: veredicto F3,
//! rama no-ejecutada (ask/deny) y ejecución aprobada con timeout.

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::hooks::EventoHook;
use crate::llm::{AiMessage, AiToolCall};
use crate::pregunta::procesar_pregunta;

use super::EstadoTurno;
use super::PasoTool;
use crate::nucleo::runtime::{decidir_permiso, AgentRuntime, VerdictoPermiso};

impl AgentRuntime {
    /// [059A-S3] Una tool del lote: emite `ToolStart`, resuelve el veredicto de
    /// permiso F3 y delega en la rama correspondiente (no-ejecutada vs
    /// ejecución real).
    pub(crate) async fn procesar_una_tool(
        &self,
        estado: &mut EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        call: &AiToolCall,
        tx: &Sender<AgenteEvento>,
    ) -> Result<PasoTool> {
        let _ = tx
            .send(AgenteEvento::ToolStart {
                tool: call.nombre.clone(),
                argumentos: call.argumentos.clone(),
            })
            .await;

        /* [318A-15 F3] Permisos por tool (ask/allow/deny): política por tool
         * con herencia del modo (predeterminado → ask para efecto; meta →
         * deny para efecto; autonomo → allow) y override por conversación. El
         * SSE es unidireccional: `ask` emite `RequiereAprobacion` y omite la
         * ejecución (el LLM recibe el estado y pide confirmación); `deny`
         * (override o modo meta) deniega y NO se reintenta en el turno. La
         * decisión es pura (`decidir_permiso`); aquí solo se emite. */
        let permiso = self.registry.permiso_para_llamada(
            &call.nombre,
            &call.argumentos,
            &self.modo_efectivo(),
        );
        let verdicto = decidir_permiso(permiso, estado.denegadas_en_turno.contains(&call.nombre));
        if verdicto != VerdictoPermiso::Ejecutar {
            let aprobada_en_espera = self
                .manejar_verdicto_no_ejecutar(estado, call, verdicto, tx)
                .await?;
            if !aprobada_en_espera {
                return Ok(PasoTool::Continua);
            }
            /* [129A-3] Aprobada en espera: cae a la ejecución de abajo, en
             * este mismo turno y sin reenvío. */
        }
        /* [209A-1 F1] `sesion_llm` ES el `conversacion_id` (ver
         * `EstadoTurno`): la tool `comando` lo adjunta a `ConsolaInicio`. */
        self.ejecutar_tool_aprobada(estado, user_id, turno_id, estado.sesion_llm, call, tx)
            .await
    }

    /// [059A-S3] Veredicto distinto de Ejecutar: empuja el par
    /// assistant(tool_call)/tool con el mensaje según el veredicto, registra la
    /// denegación y emite los eventos (petición de aprobación o denegación).
    /// Devuelve `true` solo en modo espera (129A-3, solo desktop): la petición
    /// fue aprobada y el llamante debe ejecutar la tool pendiente en este
    /// mismo turno. En ese camino no se empuja ningún mensaje (la ejecución
    /// empuja su propio par assistant/tool) ni se toca `denegadas_en_turno`
    /// (aprobar es una vez: la siguiente llamada igual vuelve a preguntar).
    async fn manejar_verdicto_no_ejecutar(
        &self,
        estado: &mut EstadoTurno,
        call: &AiToolCall,
        verdicto: VerdictoPermiso,
        tx: &Sender<AgenteEvento>,
    ) -> Result<bool> {
        /* [Bloque 3, F4] Hook `PermissionRequest` (bloqueable, claurst exit 2):
         * un hook que veta la petición la convierte en denegación automática —
         * el usuario no recibe la pregunta y la tool queda denegada por
         * política. Solo aplica a la primera petición (`Preguntar`); las
         * repetidas ya están registradas y no vuelven a preguntar. Sin hooks
         * configurados es un no-op que no cambia el flujo de aprobación. */
        let vetada_por_hook =
            verdicto == VerdictoPermiso::Preguntar && self.peticion_vetada_por_hook(call).await;
        let mut verdicto = if vetada_por_hook {
            VerdictoPermiso::Denegar
        } else {
            verdicto
        };
        /* [129A-3] Espera en turno (solo desktop): pausar y continuar sin
         * reenvío. `false` = aprobada: el llamante ejecuta la tool pendiente
         * en este mismo turno (aquí no se empuja nada en ese camino). */
        let nota = match self.pausa_por_aprobacion_en_turno(call, &mut verdicto, tx).await? {
            None => return Ok(true),
            Some(nota) => nota,
        };
        /* [318A-10 02-09-2026] El tool DEBE llevar el mismo tool_call_id que la
         * tool_call del assistant previo (contrato OpenAI). */
        self.empujar_tool_call_asistente(estado, call);
        let primera_vez = estado.denegadas_en_turno.insert(call.nombre.clone());
        let (eventos, mensaje_tool, resumen) = self.eventos_y_mensaje_para_veredicto(
            call,
            verdicto,
            primera_vez,
            vetada_por_hook,
            nota.as_deref(),
        );
        if !eventos.is_empty() {
            /* [318A-15 F0] Telemetría: acción bloqueada emitida. */
            self.telemetria().registrar_denegacion();
            for ev in eventos {
                let _ = tx.send(ev).await;
            }
        }
        let _ = tx
            .send(AgenteEvento::ToolResult {
                tool: call.nombre.clone(),
                ok: false,
                resumen,
                diff: None,
                consola_id: None,
                salida: None,
            })
            .await;
        self.empujar_mensaje_tool_denegado(estado, call, &mensaje_tool);
        Ok(false)
    }

    /// [Partición funcion-larga] Mensajes y eventos para un veredicto
    /// no-ejecutado: extraído de `manejar_verdicto_no_ejecutar` (superaba 100
    /// líneas efectivas). Puro salvo el registro de la petición `ask`.
    fn eventos_y_mensaje_para_veredicto(
        &self,
        call: &AiToolCall,
        verdicto: VerdictoPermiso,
        primera_vez: bool,
        vetada_por_hook: bool,
        nota: Option<&str>,
    ) -> (Vec<AgenteEvento>, String, String) {
        let por_politica = vetada_por_hook
            || (self.registry.tiene_efecto(&call.nombre) && self.modo_efectivo() == "meta");
        match verdicto {
            VerdictoPermiso::Preguntar => {
                /* [318A-16 F2] Canal explícito: cada `ask` registra una
                 * petición con `id` y la emite para que la UI responda
                 * (Rechazar / Permitir / Permitir siempre). `RequiereAprobacion`
                 * se conserva por compatibilidad con los consumidores previos. */
                let id = Uuid::new_v4().to_string();
                let clasificacion =
                    self.registry.clasificar_llamada(&call.nombre, &call.argumentos);
                self.registry
                    .registrar_peticion(crate::aprobacion::PeticionAprobacion::nueva(
                        &id,
                        call.nombre.clone(),
                        call.argumentos.clone(),
                        clasificacion.clone(),
                    ));
                (
                    eventos_pregunta(id, call, clasificacion),
                    format!(
                        "[{} REQUIERE APROBACIÓN DEL USUARIO] La acción no se ejecutó; explica al usuario qué se hará y pide confirmación.",
                        call.nombre
                    ),
                    "requiere_aprobacion".to_string(),
                )
            }
            VerdictoPermiso::RepetidoPregunta => (
                vec![],
                format!(
                    "[{} REQUIERE APROBACIÓN DEL USUARIO (repetido)] Sigue pendiente de aprobación: no insistas, explica y espera la confirmación del usuario.",
                    call.nombre
                ),
                "requiere_aprobacion".to_string(),
            ),
            VerdictoPermiso::Denegar | VerdictoPermiso::RepetidoDenegado => {
                /* deny: silencioso de schema (arriba) + fail-closed si aun así
                 * se propone (override cambiado a mitad de turno, modo meta,
                 * hook que vetó la petición, etc.). Motivo para la UI. */
                let motivo =
                    ["denegada_por_usuario", "denegada_por_politica"][usize::from(por_politica)]
                        .to_string();
                let eventos = eventos_denegacion(verdicto, call, &motivo);
                let mensaje = mensaje_denegacion(call, &motivo, primera_vez, nota);
                (eventos, mensaje, "permiso_denegado".to_string())
            }
            // sentinela-ok(panico-en-produccion-rs): solo se llama con veredictos no-Ejecutar; el brazo existe por exhaustividad del enum.
            VerdictoPermiso::Ejecutar => unreachable!("filtrado arriba"),
        }
    }

    /// [129A-3] Pausa de espera en turno (solo desktop): si el veredicto es
    /// `Preguntar` y hay espera armada, aguarda la decisión del usuario.
    /// `None` = aprobada (el llamante ejecuta la tool en espera en este mismo
    /// turno, sin empujar nada aquí); `Some(nota)` = rechazada (deja
    /// `verdicto` en `Denegar`; el brazo `Denegar` ya la informa como
    /// `denegada_por_usuario`, con la nota del usuario si la hubo).
    /// `Some(None)` también en modo entre-turnos o espera degradada (el
    /// llamante sigue el trato clásico).
    async fn pausa_por_aprobacion_en_turno(
        &self,
        call: &AiToolCall,
        verdicto: &mut VerdictoPermiso,
        tx: &Sender<AgenteEvento>,
    ) -> std::result::Result<Option<Option<String>>, crate::error::Error> {
        if *verdicto != VerdictoPermiso::Preguntar {
            return Ok(Some(None));
        }
        match self.esperar_aprobacion_en_turno(call, tx).await {
            Some(Ok(())) => Ok(None),
            Some(Err(nota)) => {
                *verdicto = VerdictoPermiso::Denegar;
                Ok(Some(nota))
            }
            None => Ok(Some(None)),
        }
    }

    /// [129A-3] Pausa el turno en una petición de aprobación (modo espera,
    /// solo desktop): registra la petición, emite los eventos para la tarjeta
    /// y aguarda la decisión del usuario. `Some(Ok(()))` = aprobar / esta
    /// sesión / siempre (ejecutar ahora en este mismo turno); `Some(Err(nota))`
    /// = rechazar (con la nota opcional del usuario); `None` = modo
    /// entre-turnos (el llamante sigue el trato clásico) o espera degradada
    /// (SSE cerrado o canal perdido: mensaje de espera en vez de colgar el
    /// turno). Nunca deniega en silencio.
    async fn esperar_aprobacion_en_turno(
        &self,
        call: &AiToolCall,
        tx: &Sender<AgenteEvento>,
    ) -> Option<std::result::Result<(), Option<String>>> {
        if !self.registry.espera_aprobacion_en_turno() {
            return None;
        }
        let id = Uuid::new_v4().to_string();
        let clasificacion = self.registry.clasificar_llamada(&call.nombre, &call.argumentos);
        let espera = self.registry.registrar_peticion(
            crate::aprobacion::PeticionAprobacion::nueva(
                &id,
                call.nombre.clone(),
                call.argumentos.clone(),
                clasificacion.clone(),
            ),
        )?;
        let _ = tx
            .send(AgenteEvento::PeticionAprobacion {
                id,
                tool: call.nombre.clone(),
                argumentos: call.argumentos.clone(),
                clasificacion,
            })
            .await;
        let _ = tx
            .send(AgenteEvento::RequiereAprobacion {
                tool: call.nombre.clone(),
                argumentos: call.argumentos.clone(),
            })
            .await;
        /* SSE cerrado (ventana cerrada o turno cancelado sin abort):
         * terminar con mensaje de espera en vez de colgar. */
        let recibida = tokio::select! {
            respuesta = espera => Some(respuesta),
            _ = tx.closed() => None,
        };
        match recibida {
            Some(Ok(
                crate::aprobacion::RespuestaAprobacion::Aprobar
                | crate::aprobacion::RespuestaAprobacion::Sesion
                | crate::aprobacion::RespuestaAprobacion::Siempre,
            )) => Some(Ok(())),
            Some(Ok(crate::aprobacion::RespuestaAprobacion::Rechazar)) => Some(Err(None)),
            Some(Ok(crate::aprobacion::RespuestaAprobacion::RechazarConNota(nota))) => {
                Some(Err(Some(nota)))
            }
            /* Emisor perdido (la petición fue supersedida por otra del
             * mismo turno antes de responder): degradar al clásico. */
            Some(Err(_)) => aviso_espera_degradada(call, "petición supersedida"),
            None => aviso_espera_degradada(call, "canal de eventos cerrado"),
        }
    }

    /// [Bloque 3, F4] Hook `PermissionRequest` (bloqueable, claurst exit 2):
    /// devuelve `true` si un hook veta la petición, lo que la convierte en
    /// denegación automática (el usuario no recibe la pregunta y la tool queda
    /// denegada por política). Solo aplica a la primera petición (`Preguntar`);
    /// las repetidas ya están registradas y no vuelven a preguntar. Sin hooks
    /// configurados es un no-op que no cambia el flujo de aprobación.
    async fn peticion_vetada_por_hook(&self, call: &AiToolCall) -> bool {
        self.disparar_hook(
            EventoHook::PermissionRequest,
            serde_json::json!({
                "tool": call.nombre.clone(),
                "tool_input": call.argumentos.clone(),
            }),
        )
        .await
    }

    /// [059A-S3] Assistant con la tool_call: obligatorio antes del tool
    /// (contrato OpenAI; sin él el proveedor responde 400).
    fn empujar_tool_call_asistente(&self, estado: &mut EstadoTurno, call: &AiToolCall) {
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
    }

    /// [059A-S3] Empuja el mensaje de rol `tool` (con su tool_call_id) que
    /// cierra la tool_call denegada en el historial.
    fn empujar_mensaje_tool_denegado(
        &self,
        estado: &mut EstadoTurno,
        call: &AiToolCall,
        mensaje_tool: &str,
    ) {
        let mut tool_msg = AiMessage::texto("tool", mensaje_tool);
        tool_msg.tool_call_id = Some(call.id.clone());
        estado.mensajes.push(tool_msg);
    }

    /// [059A-S3] Tool con veredicto Ejecutar: la lanza con timeout (excepto
    /// `task` → subagente y `ask_user` → pregunta), registra uso/telemetría y
    /// empuja assistant(tool_call)/tool al historial. Devuelve el control de
    /// flujo (conexión cortada o `ask_user` terminan el turno).
    async fn ejecutar_tool_aprobada(
        &self,
        estado: &mut EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        conversacion_id: Uuid,
        call: &AiToolCall,
        tx: &Sender<AgenteEvento>,
    ) -> Result<PasoTool> {
        /* [318A-15 F4] tool `task`: sesión hija efímera (ver
         * `ejecutar_subagente`). El resto de tools van con timeout. */
        /* [318A-15 F6] Ventana de seguridad: marcar la tool en curso durante la
         * ejecución para que el siguiente `preparar_con` no compacte en medio
         * de un tool_call largo. Un panic que aborta el turno deja el flag en
         * true, pero el runtime del turno se descarta igualmente (la siguiente
         * conversación crea uno nuevo). */
        self.tool_en_curso
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let t0_ejecucion = std::time::Instant::now();
        let resultado: Result<crate::tool::AgentToolResult> = if call.nombre == "task" {
            self.ejecutar_subagente_desde_llamada(user_id, turno_id, call, tx)
                .await
        } else if call.nombre == "ask_user" {
            /* [Bloque 3, F1] Pregunta al usuario en medio del turno: valida,
             * registra pendiente, emite `Pregunta` y el turno termina. */
            procesar_pregunta(&self.registry, call, tx).await
        } else {
            tokio::time::timeout(
                self.turno_config.timeout_tool,
                self.ejecutar_tool(user_id, turno_id, conversacion_id, call, tx),
            )
            .await
            .unwrap_or_else(|_| {
                Err(crate::error::Error::Validacion(format!(
                    "Timeout: la tool '{}' tardó más de {}s",
                    call.nombre,
                    self.turno_config.timeout_tool.as_secs()
                )))
            })
        };
        self.tool_en_curso
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let (ok, contenido, resumen, diff, evento_extra, consola_id) = match resultado {
            Ok(r) => (
                r.ok,
                r.contenido.clone(),
                r.resumen.clone(),
                r.diff.clone(),
                r.evento_extra.clone(),
                r.consola_id.clone(),
            ),
            Err(error) => (
                false,
                format!("Error: {error}"),
                "error".to_string(),
                None,
                None,
                None,
            ),
        };
        estado.tools_ejecutadas += 1;
        /* [318A-15 F0] Telemetría: uso/fallo/duración de la tool (el timeout
         * cuenta como fallo; `task` registra la delegación aquí y las tools del
         * hijo en su propio bucle). */
        self.telemetria().registrar_uso(
            &call.nombre,
            ok,
            t0_ejecucion.elapsed().as_millis() as u64,
        );
        let _ = tx
            .send(AgenteEvento::ToolResult {
                tool: call.nombre.clone(),
                ok,
                resumen: resumen.clone(),
                diff: diff.clone(),
                consola_id,
                salida: crate::tool::recortar_salida(&contenido),
            })
            .await;
        /* [109A-5 F2] Plan visible: además del resultado textual, la lista
         * completa de tareas viaja como evento propio para que la UI la pinte
         * sin parsear el texto del plan. Solo tras una acción correcta (una
         * acción fallida no cambia la lista) y solo para `ListaTodo`. */
        if ok && call.nombre == "todo" {
            self.emitir_tareas(tx, false).await;
        }
        /* [069A-1 F6] Emitir evento_extra si la tool lo incluye (p. ej.
         * ToolNavegador con captura base64). Se emite después de ToolResult
         * para que el front lo reciba como evento adicional. */
        if let Some(ev) = &evento_extra {
            let _ = tx.send(ev.clone()).await;
        }
        /* Cancelación real: si el SSE se cortó a mitad de la ejecución de
         * tools, no seguimos con el resto de tool_calls. */
        if tx.is_closed() {
            return Ok(PasoTool::CerrarConexion);
        }
        /* [Bloque 3, F1] `ask_user` termina el turno: la respuesta del usuario
         * llega como su siguiente mensaje. No se persiste respuesta final. */
        if call.nombre == "ask_user" {
            return Ok(PasoTool::PreguntaUsuario);
        }
        /* El resultado vuelve al LLM como mensaje de tool (contrato OpenAI:
         * assistant con tool_calls + tool con tool_call_id). */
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
            content: serde_json::Value::String(format!(
                "[resultado de {}{}]\n{contenido}",
                call.nombre,
                if ok { "" } else { " (ERROR)" }
            )),
            tool_calls: None,
            tool_call_id: Some(call.id.clone()),
            reasoning_content: None,
        });
        Ok(PasoTool::Continua)
    }
}

/// Eventos de un veredicto de denegación: solo `Denegar` emite el aviso a la
/// UI; `RepetidoDenegado` ya lo emitió antes. Extraído para bajar anidación.
fn eventos_denegacion(
    verdicto: VerdictoPermiso,
    call: &AiToolCall,
    motivo: &str,
) -> Vec<AgenteEvento> {
    if verdicto == VerdictoPermiso::Denegar {
        vec![AgenteEvento::PermisoDenegado {
            tool: call.nombre.clone(),
            motivo: motivo.to_string(),
        }]
    } else {
        vec![]
    }
}

/// Eventos de una petición de aprobación: canal explícito con id y el aviso
/// clásico `RequiereAprobacion` por compatibilidad. Extraído para bajar
/// anidación en `eventos_y_mensaje_para_veredicto`.
fn eventos_pregunta(
    id: String,
    call: &AiToolCall,
    clasificacion: String,
) -> Vec<AgenteEvento> {
    vec![
        AgenteEvento::PeticionAprobacion {
            id,
            tool: call.nombre.clone(),
            argumentos: call.argumentos.clone(),
            clasificacion,
        },
        AgenteEvento::RequiereAprobacion {
            tool: call.nombre.clone(),
            argumentos: call.argumentos.clone(),
        },
    ]
}

/// Mensaje que ve el modelo tras una denegación; distingue la primera vez de
/// una repetición para no insistir. Extraído para bajar anidación.
fn mensaje_denegacion(
    call: &AiToolCall,
    motivo: &str,
    primera_vez: bool,
    nota: Option<&str>,
) -> String {
    let base = if primera_vez {
        format!(
            "[{} DENEGADA ({})] El usuario no autorizó esta acción; NO la reintentes. Continúa con otras herramientas o explica el plan alternativo.",
            call.nombre, motivo
        )
    } else {
        format!(
            "[{} DENEGADA ({}) — repetida] Ya se te indicó que esta tool está denegada; NO la vuelvas a proponer en este turno.",
            call.nombre, motivo
        )
    };
    match nota.map(str::trim).filter(|n| !n.is_empty()) {
        Some(texto) => format!("{base} Nota del usuario: «{texto}». Tenla en cuenta."),
        None => base,
    }
}

/// Aviso de espera degradada al clásico (petición supersedida o SSE cerrado):
/// deja rastro en stderr y devuelve `None` para que el turno siga. Extraído
/// para que las ramas del `select!` no aniden.
fn aviso_espera_degradada(
    call: &AiToolCall,
    motivo: &str,
) -> Option<std::result::Result<(), Option<String>>> {
    eprintln!(
        "[glory] espera de aprobación degradada para {}: {motivo}, el turno sigue en clásico",
        call.nombre
    );
    None
}
