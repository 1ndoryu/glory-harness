//! Worker de la TUI (`chat --tui`): comandos `/`, construcción perezosa del
//! harness, ejecución del turno cancelable (Esc) y relevo de eventos al
//! contrato `AgenteEvento`. Separado de `bucle.rs` para mantener ambos bajo
//! el tope de líneas efectivas.

use super::gate::resolver_gate_aprobaciones;
use super::paleta::AYUDA_TUI;
use super::*;
use crate::ui::exportar::ItemExport;

/// Resultado de procesar una línea de comando `/` en el worker de la TUI.
pub(crate) enum ComandoTui {
    /// Terminar la sesión (el worker envía `Fin` y rompe el bucle).
    Salir,
    /// Conversación reseteada (id + transcripción): siguiente línea sin turno.
    NuevaConversacion,
    /// `/export` atendido: siguiente línea sin turno.
    Exportar,
    /// Comando personalizado expandido: sustituye el texto del usuario.
    Enviar(String),
    /// Ayuda mostrada o comando desconocido avisado: siguiente línea sin turno.
    Descartar,
}

/// Procesa los comandos `/` del worker de la TUI (mismo conjunto que el REPL
/// lineal más `/modo`, `/plan` y `/undo` de V63, con la mutación de estado en
/// `comandos.rs` para que el bucle del worker quede como despachador fino).
/// Fuera de turno: no ejecuta ninguna tool.
pub(crate) fn manejar_comando_tui(texto: &str, ctx: &mut comandos::CtxComando<'_>) -> ComandoTui {
    let tx = ctx.tx;
    match texto {
        "/salir" | "/exit" | "/quit" => ComandoTui::Salir,
        "/nuevo" | "/reset" => {
            ctx.sesion.conversacion_id = Uuid::new_v4();
            ctx.sesion.transcripcion.clear();
            let _ = tx.send(EventoTui::NuevaConversacion);
            let _ = tx.send(EventoTui::Aviso(
                "conversación nueva (el agente ya no recuerda lo anterior)".into(),
            ));
            ComandoTui::NuevaConversacion
        }
        s if s == "/export" || s.starts_with("/export ") => {
            let ruta = s.strip_prefix("/export ").map(str::trim);
            exportar_en_tui(
                tx,
                &ctx.sesion.transcripcion,
                ctx.sesion.conversacion_id,
                ruta,
            );
            ComandoTui::Exportar
        }
        "/ayuda" | "/help" | "/?" => {
            let _ = tx.send(EventoTui::Aviso(AYUDA_TUI.to_string()));
            ComandoTui::Descartar
        }
        s if s == "/modo" || s.starts_with("/modo ") => {
            let argumento = s.strip_prefix("/modo").map(str::trim);
            comandos::comando_modo(argumento, tx, ctx.sesion, ctx.opciones);
            ComandoTui::Descartar
        }
        /* [V68] `/modelo [proveedor modelo [razonamiento]]` y
         * `/modelo razonamiento <nivel>`: selector o cambio directo. */
        s if s == "/modelo" || s.starts_with("/modelo ") => {
            let argumento = s.strip_prefix("/modelo").map(str::trim);
            super::selector::comando_modelo(argumento, tx, ctx.sesion, ctx.opciones);
            ComandoTui::Descartar
        }
        /* [V68] `/sesiones`: lista las conversaciones guardadas (el cambio
         * `/sesiones <id>` se intercepta async en `spawn_worker`). */
        "/sesiones" => {
            super::selector::comando_sesiones(tx, ctx.sesion);
            ComandoTui::Descartar
        }
        "/undo" => {
            comandos::comando_undo(tx, ctx.sesion, ctx.workspace);
            ComandoTui::Descartar
        }
        "/plan" | "/plan estado" => {
            comandos::comando_plan_ver(tx, ctx.harness);
            ComandoTui::Descartar
        }
        "/plan aprobar" => {
            comandos::comando_plan_aprobar(tx, ctx.harness, ctx.sesion, ctx.workspace);
            ComandoTui::Descartar
        }
        "/plan descartar" => {
            comandos::comando_plan_descartar(tx, ctx.harness);
            ComandoTui::Descartar
        }
        _ => {
            /* [Bloque 3, F3] Comandos personalizados (`.glory/comandos/`): si
             * coincide una plantilla, el texto expandido fluye como mensaje del
             * usuario (sin el aviso de desconocido). */
            if let Some(expandido) = glory_harness_core::skill::expandir_comando(
                texto,
                ctx.comandos,
                ctx.workspace.as_deref(),
            ) {
                ComandoTui::Enviar(expandido)
            } else {
                let _ = tx.send(EventoTui::Estado(format!(
                    "comando desconocido: {texto} (usa /ayuda)"
                )));
                ComandoTui::Descartar
            }
        }
    }
}

/// Worker del turno: dueño de la conversación (id + historial acumulado).
/// Recibe las líneas del usuario, ejecuta `procesar_turno` y publica eventos
/// Siguiente línea del TUI: el reenvío pendiente tras aprobar o la cola de
/// entrada. `None` = canal cerrado (el bucle sale enviando `Fin`).
async fn siguiente_linea_tui(
    reintento: &mut Option<String>,
    rx_entrada: &mut tokio::sync::mpsc::Receiver<String>,
) -> Option<String> {
    if let Some(linea) = reintento.take() {
        return Some(linea);
    }
    rx_entrada.recv().await
}

/// Texto listo para el turno tras procesar un posible comando slash:
/// `None` = salir del bucle; `Some(None)` = comando ya aplicado (saltar);
/// `Some(Some(texto))` = enviar ese texto al turno.
fn texto_tras_comando(texto: &str, ctx: &mut comandos::CtxComando<'_>) -> Option<Option<String>> {
    if !texto.starts_with('/') {
        return Some(Some(texto.to_string()));
    }
    match manejar_comando_tui(texto, ctx) {
        ComandoTui::Salir => None,
        /* [318A-16 F2] La plantilla expandida sustituye el texto y fluye
         * como mensaje al turno. */
        ComandoTui::Enviar(expandido) => Some(Some(expandido)),
        /* NuevaConversacion, Exportar y Descartar ya aplicaron su estado o
         * mostraron el aviso: siguiente línea sin turno. */
        ComandoTui::NuevaConversacion | ComandoTui::Exportar | ComandoTui::Descartar => Some(None),
    }
}

/// [V43] Construye el harness durable la primera vez que hace falta (primer
/// mensaje real). Devuelve `false` si falló (ya avisó por `tx_eventos`).
async fn asegurar_harness(
    harness: &mut Option<HarnessCli>,
    opciones: &OpcionesRun,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) -> bool {
    if harness.is_some() {
        return true;
    }
    match construir_harness_durable(opciones).await {
        Ok(h) => {
            // [069A-3] Avisos de escritorio solo si el operador los pidió.
            crate::notificar::aplicar_notificacion(&h.runtime, opciones.notificar);
            *harness = Some(h);
            true
        }
        Err(e) => {
            let _ = tx_eventos.send(EventoTui::Error(e));
            false
        }
    }
}

/// [V85] Atiende `/compactar [instrucción]` fuera de turno: asegura el
/// harness (como el despacho normal) y delega en `comandos::compactar_en_tui`.
async fn atender_compactar(
    harness: &mut Option<HarnessCli>,
    opciones: &OpcionesRun,
    sesion: &comandos::SesionTui,
    texto: &str,
    tx_eventos: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) {
    let instruccion = texto
        .strip_prefix("/compactar")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    if !asegurar_harness(harness, opciones, tx_eventos).await {
        return;
    }
    let Some(h) = harness.as_ref() else {
        return;
    };
    comandos::compactar_en_tui(h, sesion.conversacion_id, instruccion, tx_eventos).await;
}

/// a la UI. El historial sale de la persistencia real (misma fuente que el
/// REPL); los errores se muestran en vivo vía `EventoTui`.
pub(crate) fn spawn_worker(
    opciones: OpcionesRun,
    mut rx_entrada: tokio::sync::mpsc::Receiver<String>,
    tx_eventos: tokio::sync::mpsc::UnboundedSender<EventoTui>,
    comandos: Vec<glory_harness_core::skill::ComandoSlash>,
    workspace: Option<std::path::PathBuf>,
    mut rx_cancelar: tokio::sync::mpsc::Receiver<()>,
) {
    tokio::spawn(async move {
        /* [V63] El modo inicial sale de `--modo` (default `predeterminado`);
         * `/modo` y `Tab` lo cambian en `sesion.modo` y viaja en cada turno. */
        let modo_inicial = opciones
            .modo
            .as_deref()
            .map(str::trim)
            .filter(|m| !m.is_empty())
            .unwrap_or("predeterminado")
            .to_string();
        let mut sesion = comandos::SesionTui::nueva(modo_inicial);
        let mut opciones = opciones;
        /* [V43] Harness perezoso: se construye al primer mensaje real (no en
         * los comandos slash ni en el arranque); si falla, se avisa en la UI
         * y el worker sigue vivo para reintentar. */
        let mut harness: Option<HarnessCli> = None;
        /* [318A-16 F2] Mensaje a reintentar tras resolver aprobaciones con
         * palabras clave (misma semántica que el REPL): el agente re-propone
         * la tool y esta vez ejecuta. El texto libre rompe el gate y se
         * convierte directamente en el siguiente mensaje del usuario. */
        let mut reintento: Option<String> = None;
        loop {
            let es_reenvio = reintento.is_some();
            let Some(linea) = siguiente_linea_tui(&mut reintento, &mut rx_entrada).await else {
                let _ = tx_eventos.send(EventoTui::Fin);
                break;
            };
            let texto = linea.trim().to_string();
            if texto.is_empty() {
                continue;
            }
            /* [V68] `/sesiones <id>`: el cambio de conversación lee SQLite
             * (async) y se intercepta antes del despacho síncrono de `/`. */
            if let Some(id) = texto.strip_prefix("/sesiones ") {
                super::selector::cambiar_sesion(&mut sesion, id.trim(), &tx_eventos).await;
                continue;
            }
            /* [V85] `/compactar [instrucción]`: como `/sesiones <id>`, necesita
             * await (runtime + SQLite) y se intercepta antes del despacho de `/`. */
            if texto == "/compactar" || texto.starts_with("/compactar ") {
                atender_compactar(&mut harness, &opciones, &sesion, &texto, &tx_eventos).await;
                continue;
            }
            let mut ctx = comandos::CtxComando {
                tx: &tx_eventos,
                sesion: &mut sesion,
                comandos: &comandos,
                workspace: &workspace,
                harness: harness.as_ref(),
                opciones: &mut opciones,
            };
            let Some(tras) = texto_tras_comando(&texto, &mut ctx) else {
                let _ = tx_eventos.send(EventoTui::Fin);
                break;
            };
            /* [V68] `/modelo` cambió proveedor/modelo/razonamiento: el harness
             * perezoso se descarta y se reconstruye con las opciones nuevas en
             * el siguiente turno (la conversación sigue en SQLite). */
            if sesion.reconstruir_harness {
                harness = None;
                sesion.reconstruir_harness = false;
            }
            let Some(texto) = tras else { continue };
            if !asegurar_harness(&mut harness, &opciones, &tx_eventos).await {
                continue;
            }
            let Some(h) = harness.as_ref() else { continue };
            /* Descartar cancelaciones viejas (p. ej. Esc pulsado justo al
             * acabar el turno anterior) antes de arrancar este. */
            while rx_cancelar.try_recv().is_ok() {}
            let modo = sesion.modo.clone();
            ejecutar_turno_tui(CtxTurnoTui {
                persistencia: &h.persistencia,
                runtime: &h.runtime,
                user_id: h.user_id,
                conversacion_id: sesion.conversacion_id,
                sqlite: h.sqlite.as_deref(),
                tx_eventos: &tx_eventos,
                texto: &texto,
                es_reenvio,
                modo: Some(modo.as_str()),
                transcripcion: &mut sesion.transcripcion,
                cancelar: &mut rx_cancelar,
            })
            .await;

            let todo_resuelto = match resolver_gate_aprobaciones(
                &h.runtime,
                &mut rx_entrada,
                &tx_eventos,
                &mut reintento,
            )
            .await
            {
                None => return,
                Some(t) => t,
            };
            /* Todas las peticiones se respondieron con palabras clave:
             * reintentar el último mensaje para que el agente ejecute lo
             * aprobado (mismo comportamiento que el REPL). Si hubo texto
             * libre (`reintento` ya seteado) o una cancelación, no se
             * reenvía el mensaje original. */
            if todo_resuelto && reintento.is_none() {
                reintento = Some(texto);
            }
        }
    });
}

/// [069A-5] Ejecución de un turno de la TUI extraída de `spawn_worker`
/// (deuda funcion-larga): anota al usuario, resuelve historial + memoria,
/// corre el turno, hace sync de memoria y cierra con `FinTurno`. El error de
/// historial corta solo el turno (avisa y vuelve al bucle), nunca el worker.
struct CtxTurnoTui<'a> {
    persistencia: &'a Arc<dyn glory_harness_core::AgentPersistence>,
    runtime: &'a Arc<AgentRuntime>,
    user_id: Uuid,
    conversacion_id: Uuid,
    /// [V85] BD durable (punto de compactación): `None` en persistencia efímera.
    sqlite: Option<&'a crate::PersistenciaSqlite>,
    tx_eventos: &'a tokio::sync::mpsc::UnboundedSender<EventoTui>,
    texto: &'a str,
    es_reenvio: bool,
    /// [V63] Modo de la sesión para ESTE turno (`modo_forzado` del runtime).
    modo: Option<&'a str>,
    transcripcion: &'a mut Vec<ItemExport>,
    cancelar: &'a mut tokio::sync::mpsc::Receiver<()>,
}

async fn ejecutar_turno_tui(ctx: CtxTurnoTui<'_>) {
    let CtxTurnoTui {
        persistencia,
        runtime,
        user_id,
        conversacion_id,
        sqlite,
        tx_eventos,
        texto,
        es_reenvio,
        modo,
        transcripcion,
        cancelar,
    } = ctx;
    anotar_usuario(transcripcion, texto, es_reenvio);
    let _ = tx_eventos.send(EventoTui::MensajeUsuario(texto.to_string()));
    let _ = tx_eventos.send(EventoTui::EmpiezaTurno);

    /* [V85] Con punto de compactación persistido (`/compactar`), el turno
     * arranca del resumen + los mensajes posteriores (como el servicio). */
    let historial =
        match comandos::historial_turno_tui(persistencia, sqlite, user_id, conversacion_id).await {
            Ok(historial) => historial,
            Err(e) => {
                let _ = tx_eventos.send(EventoTui::Error(format!(
                    "no se pudo leer el historial: {e}"
                )));
                let _ = tx_eventos.send(EventoTui::FinTurno);
                return;
            }
        };
    /* [069A-4] Memoria a largo plazo antepuesta al hilo (mismo camino que
     * el REPL lineal; un fallo avisa y el turno sigue). */
    let historial = crate::memoria::anteponer_memoria(
        historial,
        crate::memoria::bloque_memoria_para_turno(
            persistencia,
            user_id,
            runtime.turno_config.ambito_memoria,
            texto,
            runtime.turno_config.incluir_memoria,
            runtime.turno_config.incluir_skills,
        )
        .await,
    );

    let tx_ev = tx_eventos.clone();
    match procesar_turno_cancelable_con_modo(
        Arc::clone(runtime),
        user_id,
        conversacion_id,
        historial,
        texto.to_string(),
        modo,
        cancelar,
        move |evento| relevar_evento(&tx_ev, &evento),
    )
    .await
    {
        Ok(respuesta) if respuesta.cancelado => {
            anotar_asistente(transcripcion, &respuesta);
            let _ = tx_eventos.send(EventoTui::Aviso(
                "turno interrumpido por el usuario (Esc)".into(),
            ));
        }
        Ok(respuesta) => {
            anotar_asistente(transcripcion, &respuesta);
            /* [V63] Modo plan: si el turno dejó una propuesta con cambios, se
             * anuncia en la conversación (/plan aprobar · /plan descartar). */
            comandos::anunciar_plan(runtime, tx_eventos);
            /* [069A-4] Sync post-turno (mejor esfuerzo con aviso). */
            // sentinela-ok(sqlite-carga-N-consultas): sync post-turno: corre tras el run del que depende; fases secuenciales, no fan-out N+1.
            crate::memoria::sincronizar_memoria_tras_turno(
                persistencia,
                user_id,
                runtime.turno_config.ambito_memoria,
                &respuesta.texto,
                texto,
                "turno:tui",
            )
            .await;
        }
        Err(err) => {
            let _ = tx_eventos.send(EventoTui::Error(format!("el turno falló: {err}")));
        }
    }
    let _ = tx_eventos.send(EventoTui::FinTurno);
}

/// [V71] Ruta del archivo que toca una tool (`ruta`, `archivo`, `path` o
/// `file` en sus argumentos), para el panel lateral de archivos tocados.
fn ruta_de_tool(argumentos: &serde_json::Value) -> Option<String> {
    ["ruta", "archivo", "path", "file"]
        .iter()
        .find_map(|clave| argumentos.get(*clave).and_then(|v| v.as_str()))
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
}

/// [V109] Argumentos de una tool para el detalle de la TUI: `None` si vienen
/// vacíos (`null` o `{}`), que no aportan nada al desplegar.
fn argumentos_de_tool(argumentos: &serde_json::Value) -> Option<serde_json::Value> {
    if argumentos.is_null() || argumentos.as_object().is_some_and(|o| o.is_empty()) {
        return None;
    }
    Some(argumentos.clone())
}

/// Publica un evento del contrato hacia la UI desde el hilo del runtime.
/// Canal sin límite: `send` es síncrono y nunca bloquea, así que no puede
/// paniquear con "Cannot block the current thread from within a runtime"
/// (bug real 02-09-2026) y no se pierden tokens por un canal lleno.
pub(crate) fn relevar_evento(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    evento: &AgenteEvento,
) {
    let evt = match evento {
        AgenteEvento::Token { texto } => EventoTui::Token(texto.clone()),
        /* [129A-2] Pensamiento en la barra de estado del TUI: los deltas en
         * vivo saturarían el render; el resumen completo deja su primera
         * línea como testigo de que el modelo razonó. */
        AgenteEvento::RazonamientoDelta { .. } => return,
        AgenteEvento::Razonamiento { texto } => {
            let primera = texto.lines().next().unwrap_or("").trim().to_string();
            if texto.trim().is_empty() {
                return;
            }
            /* [V71] El pensamiento completo va al bloque plegable del
             * asistente (Ctrl+R); la barra conserva el testigo [pensando]. */
            let _ = tx.send(EventoTui::RazonamientoTexto(texto.clone()));
            if !primera.is_empty() {
                let _ = tx.send(EventoTui::Estado(format!("[pensando] {primera}")));
            }
            return;
        }
        AgenteEvento::ToolStart { tool, argumentos } => EventoTui::ToolInicio {
            tool: tool.clone(),
            ruta: ruta_de_tool(argumentos),
            argumentos: argumentos_de_tool(argumentos),
        },
        AgenteEvento::ToolResult {
            tool,
            ok,
            resumen,
            diff,
            salida,
            ..
        } => EventoTui::ToolFin {
            tool: tool.clone(),
            ok: *ok,
            resumen: if resumen.is_empty() {
                None
            } else {
                Some(resumen.clone())
            },
            diff: diff.clone(),
            salida: salida.clone().filter(|s| !s.trim().is_empty()),
        },
        AgenteEvento::SubagenteInicio {
            perfil,
            instruccion,
        } => EventoTui::Estado(format!(
            "[subagente {perfil}] {}",
            instruccion.lines().next().unwrap_or("")
        )),
        AgenteEvento::SubagenteFin { ok, .. } => EventoTui::Estado(format!(
            "[subagente] {}",
            if *ok { "fin" } else { "sin resumen" }
        )),
        AgenteEvento::RequiereAprobacion { tool, .. } => {
            EventoTui::Estado(format!("{tool} requiere aprobación (modo predeterminado)"))
        }
        AgenteEvento::Error { mensaje, .. } => EventoTui::Error(mensaje.clone()),
        /* Solo los Usage por llamada al LLM traen `provider`; el cierre del
         * turno y la compactación emiten 0/0. */
        AgenteEvento::Usage {
            tokens_prompt,
            tokens_complecion,
            provider,
            ..
        } if provider.is_some() => EventoTui::Uso(*tokens_prompt, *tokens_complecion),
        AgenteEvento::UsageCache { tokens_cache } => EventoTui::UsoCache(*tokens_cache),
        /* [V63] Ocupación de la ventana de contexto (`DesgloseContexto`) para
         * el indicador `ctx N%` de la cabecera. */
        AgenteEvento::ContextoDetalle { ocupacion_pct, .. } => {
            EventoTui::Contexto(*ocupacion_pct)
        }
        _ => return,
    };
    let _ = tx.send(evt);
}
