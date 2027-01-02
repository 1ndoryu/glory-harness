//! [059A-15 S2] Split mecánico de `tui.rs`: bucle de UI, worker y relevador de eventos. Movimiento puro — sin
//! cambios de lógica; el contenido se cortó por rangos del archivo original.
//!
use super::render::dibujar;
use super::teclado::{manejar_raton, manejar_tecla};
use super::worker::spawn_worker;
use super::*;

/// Ejecuta `chat --tui`: pantalla completa (modo raw + alternate screen).
/// Devuelve `Err` solo si la terminal no admite la TUI; Ctrl+C/Esc/`/salir`
/// salen con `Ok(())`.
pub async fn tui(opciones: OpcionesRun) -> Result<(), String> {
    /* [V75] Tema inicial de la TUI: `GLORY_TEMA` (oscuro|claro|contraste);
     * `/tema` lo cambia en caliente y [V79] lo persiste para las próximas
     * sesiones. */
    super::paleta::iniciar_tema();
    /* [V43] El harness durable (BD sqlite, runtime, tools) se construye en el
     * worker al primer mensaje: la TUI arranca y queda en reposo sin abrirlo
     * (menor PSS interactivo). La cabecera sale de las opciones/workspace. */
    let workspace = workspace_de_opciones(opciones.dir.as_ref());
    /* [Bloque 3, F3] Comandos slash personalizados del workspace: las
     * plantillas se expanden en el worker ANTES de enviar el mensaje al
     * turno; los built-ins mandan (fail-closed). */
    let comandos = workspace
        .as_deref()
        .map(|ws| {
            glory_harness_core::skill::descubrir_comandos(&ws.join(".glory").join("comandos"))
        })
        .unwrap_or_default();
    let raiz = workspace
        .as_deref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "<desconocido>".to_string());
    let provider = opciones
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("opencode-go");
    let modelo = opciones
        .modelo
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("hy4-flash");
    /* [V63] Cabecera: `modelo · ruta` (el logo `gh` y el badge del modo los
     * pinta `cabecera.rs`), más la rama git del workspace si es repo. */
    let cabecera = format!("{provider}/{modelo} · {raiz}");
    let modo_inicial = opciones
        .modo
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("predeterminado")
        .to_string();
    let git = workspace
        .as_deref()
        .and_then(|ws| glory_harness_core::prompt::info_git(&ws.to_string_lossy()));
    /* [V71] Ruta del workspace para la bienvenida y el panel lateral. */
    let workspace_ui = workspace
        .as_deref()
        .map(|p| p.to_string_lossy().into_owned());

    let (tx_entrada, rx_entrada) = tokio::sync::mpsc::channel::<String>(16);
    let (tx_eventos, rx_eventos) = tokio::sync::mpsc::unbounded_channel::<EventoTui>();
    /* [V60] Señal de cancelación del turno en curso (`Esc` con el worker
     * ocupado): la UI envía `()` y el worker corta el stream sin salir. */
    let (tx_cancelar, rx_cancelar) = tokio::sync::mpsc::channel::<()>(1);
    spawn_worker(opciones, rx_entrada, tx_eventos, comandos, workspace, rx_cancelar);

    /* Bucle de UI en modo raw. Si la terminal no lo soporta (p. ej. salida
     * redirigida), fallamos pronto con la causa, sin pantallas a medias. */
    enable_raw_mode().map_err(|e| format!("no se pudo activar modo raw: {e}"))?;
    let mut terminal = match Terminal::new(CrosstermBackend::new(io::stdout())) {
        Ok(t) => t,
        Err(e) => {
            let _ = disable_raw_mode();
            return Err(format!("no se pudo iniciar la TUI: {e}"));
        }
    };
    let _ = crossterm::execute!(
        terminal.backend_mut(),
        EnterAlternateScreen,
        EnableMouseCapture,
        EnableBracketedPaste
    );

    let resultado = bucle_ui(
        &mut terminal,
        rx_eventos,
        tx_entrada,
        tx_cancelar,
        &cabecera,
        &modo_inicial,
        git,
        workspace_ui,
    )
    .await;

    /* Restaurar terminal pase lo que pase. */
    let _ = crossterm::execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        DisableBracketedPaste
    );
    let _ = terminal.show_cursor();
    let _ = disable_raw_mode();
    resultado
}


/// [059A-S3] Aplica un evento del worker al estado de la UI y al historial de
/// ↑↓. `Fin` marca `salir` (el drenador corta tras aplicarlo).
pub(crate) fn aplicar_evento_tui(
    ui: &mut UiEstado,
    historial: &mut Vec<String>,
    historial_idx: &mut usize,
    ev: EventoTui,
) {
    match ev {
        EventoTui::MensajeUsuario(t) => {
            ui.push_usuario(t.clone());
            if historial.last() != Some(&t) {
                historial.push(t);
            }
            *historial_idx = historial.len();
        }
        EventoTui::EmpiezaTurno => {
            ui.push_asistente();
            ui.ocupado = true;
            ui.estado = String::new();
        }
        EventoTui::Token(t) => ui.push_token(&t),
        EventoTui::RazonamientoTexto(t) => ui.push_razonamiento(&t),
        EventoTui::ToolInicio {
            tool,
            ruta,
            argumentos,
        } => {
            ui.tool_inicio(tool, argumentos);
            if let Some(r) = ruta {
                ui.registrar_archivo(r);
            }
        }
        EventoTui::ToolFin {
            tool,
            ok,
            resumen,
            diff,
            salida,
        } => ui.tool_fin(&tool, ok, resumen, diff, salida),
        EventoTui::Error(e) => ui.push_error(e),
        EventoTui::Estado(e) => ui.estado = e,
        EventoTui::Uso(prompt, complet) => ui.uso.sumar(prompt, complet),
        EventoTui::UsoCache(cache) => ui.uso.sumar_cache(cache),
        EventoTui::Modo(modo) => ui.modo = modo,
        EventoTui::Contexto(pct) => ui.contexto_pct = Some(pct),
        EventoTui::Aviso(t) => ui.push_aviso(t),
        EventoTui::NuevaConversacion => ui.reiniciar_conversacion(),
        EventoTui::Selector(s) => ui.selector = Some(s),
        EventoTui::Aprobacion(p) => ui.aprobacion = Some(p),
        EventoTui::CargarConversacion(bloques) => ui.reemplazar_conversacion(bloques),
        EventoTui::Modelo(prov, modelo) => ui.modelo = Some(format!("{prov}/{modelo}")),
        EventoTui::Razonamiento(nivel) => ui.razonamiento = nivel,
        EventoTui::FinTurno => {
            ui.ocupado = false;
            /* El aviso de razonamiento y el de cancelación son transitorios
             * del turno: al cerrar dejan libre la barra para el uso (los
             * errores sí se conservan). */
            if ui.estado.starts_with("[pensando]") || ui.estado.starts_with("cancelando") {
                ui.estado.clear();
            }
        }
        EventoTui::Fin => {
            ui.salir = true;
        }
    }
}

/// Atiende un evento de terminal: ratón (scroll), pegado o tecla. `false` =
/// salir del bucle (Esc sin turno o Ctrl+C).
pub(crate) async fn atender_evento(
    ev: Event,
    ui: &mut UiEstado,
    historial: &mut [String],
    historial_idx: &mut usize,
    tx_entrada: &tokio::sync::mpsc::Sender<String>,
    tx_cancelar: &tokio::sync::mpsc::Sender<()>,
) -> bool {
    match ev {
        Event::Mouse(m) => {
            manejar_raton(ui, m);
            true
        }
        Event::Paste(texto) => {
            ui.pegar(&texto);
            true
        }
        Event::Key(k) if matches!(k.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
            manejar_tecla(ui, historial, historial_idx, tx_entrada, tx_cancelar, k).await
        }
        _ => true,
    }
}

/// Bucle de UI: drena eventos del worker, lee teclado con `poll(50ms)` y
/// redibuja solo cuando algo cambió (evento del worker, tecla/ratón/pegado o
/// redimensionado). En reposo no se repinta: CPU ~0 % (V61). Sale con
/// `Ok(())` en `/salir` del worker, Esc sin turno o Ctrl+C.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn bucle_ui(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    mut rx_eventos: tokio::sync::mpsc::UnboundedReceiver<EventoTui>,
    tx_entrada: tokio::sync::mpsc::Sender<String>,
    tx_cancelar: tokio::sync::mpsc::Sender<()>,
    cabecera: &str,
    modo_inicial: &str,
    git: Option<String>,
    workspace: Option<String>,
) -> Result<(), String> {
    let mut ui = UiEstado::nuevo();
    /* [V109] Detalle inicial: `GLORY_DETALLE` o el guardado por `/detalle`. */
    ui.detalle = detalle::iniciar_detalle();
    ui.modo = modo_inicial.to_string();
    ui.git = git;
    ui.workspace = workspace;
    let mut historial: Vec<String> = Vec::new();
    let mut historial_idx: usize = 0;
    /* Primer frame y repintado solo bajo cambio: antes el bucle redibujaba
     * en cada iteración (~20 fps) aunque nada hubiera cambiado, gastando
     * ~0,6 % de un core en reposo. */
    let mut sucio = true;
    loop {
        /* 1) Drenar eventos del worker (pueden llegar durante el poll). */
        while let Ok(ev) = rx_eventos.try_recv() {
            aplicar_evento_tui(&mut ui, &mut historial, &mut historial_idx, ev);
            sucio = true;
            if ui.salir {
                break;
            }
        }
        if ui.salir {
            return Ok(());
        }
        if sucio {
            let estado_txt = ui.estado.clone();
            terminal
                .draw(|f| dibujar(f, &mut ui, cabecera, &estado_txt))
                .map_err(|e| format!("error de dibujo: {e}"))?;
            sucio = false;
        }

        /* 2) Teclado y ratón (con timeout para que el drenado siga vivo). */
        if event::poll(Duration::from_millis(50)).map_err(|e| format!("error de terminal: {e}"))? {
            let ev = event::read().map_err(|e| format!("error de terminal: {e}"))?;
            /* Un Release de tecla no cambia nada: no gasta repintado. */
            if !matches!(&ev, Event::Key(k) if k.kind == KeyEventKind::Release) {
                sucio = true;
            }
            if !atender_evento(
                ev,
                &mut ui,
                &mut historial,
                &mut historial_idx,
                &tx_entrada,
                &tx_cancelar,
            )
            .await
            {
                return Ok(());
            }
        }
    }
}
