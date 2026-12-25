use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Mock del puerto: registra altas/cancelaciones y devuelve el id pedido.
struct ProgramadorMock {
    creadas: std::sync::Mutex<Vec<NuevaTareaProgramada>>,
    canceladas: std::sync::Mutex<Vec<Uuid>>,
    entregas: std::sync::Mutex<Vec<(Uuid, bool, String)>>,
    contador: AtomicUsize,
}

impl ProgramadorMock {
    fn nuevo() -> Self {
        Self {
            creadas: std::sync::Mutex::new(Vec::new()),
            canceladas: std::sync::Mutex::new(Vec::new()),
            entregas: std::sync::Mutex::new(Vec::new()),
            contador: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl ProgramadorTareas for ProgramadorMock {
    async fn tarea_crear(&self, nueva: &NuevaTareaProgramada) -> Result<Uuid> {
        self.creadas.lock().expect("lock").push(nueva.clone());
        let n = self.contador.fetch_add(1, Ordering::SeqCst) as u64;
        Ok(Uuid::from_u64_pair(0, n + 1))
    }
    async fn tareas_listar(&self, _user_id: Uuid) -> Result<Vec<TareaProgramada>> {
        Ok(self
            .creadas
            .lock()
            .expect("lock")
            .iter()
            .map(|n| TareaProgramada {
                id: Uuid::new_v4(),
                user_id: n.user_id,
                nombre: n.nombre.clone(),
                prompt: n.prompt.clone(),
                tipo: n.tipo.clone(),
                cron_expr: Some(n.cron_expr.clone()),
                programacion: n.programacion.clone(),
                zona_horaria: n.zona_horaria.clone(),
                proxima_ejecucion: Some(n.proxima_ejecucion),
                estado: "pendiente".into(),
                creado_en: n.proxima_ejecucion,
                notificacion: n.notificacion.clone().unwrap_or_else(|| "fallos".into()),
                reintentos: n.reintentos.unwrap_or(0),
            })
            .collect())
    }
    async fn tarea_cancelar(&self, id: Uuid, _user_id: Uuid) -> Result<bool> {
        self.canceladas.lock().expect("lock").push(id);
        Ok(true)
    }
    async fn tarea_logs(
        &self,
        _id: Uuid,
        _user_id: Uuid,
        _limite: u32,
    ) -> Result<Vec<crate::ports::LogTareaEjecucion>> {
        Ok(Vec::new())
    }
    async fn tarea_registrar_log(
        &self,
        id: Uuid,
        _user_id: Uuid,
        ok: bool,
        resumen: &str,
    ) -> Result<()> {
        self.entregas
            .lock()
            .expect("lock")
            .push((id, ok, resumen.to_string()));
        Ok(())
    }
}

fn ctx_con_programador(_programador: Arc<dyn ProgramadorTareas>) -> AgentToolContext<'static> {
    let persistencia: &'static crate::contrato_tests::PersistenciaMock =
        Box::leak(Box::new(crate::contrato_tests::PersistenciaMock::default()));
    AgentToolContext {
        ambito_memoria: crate::ports::AmbitoMemoria::Global,
        user_id: Uuid::new_v4(),
        persistencia,
        web_fetch: None,
        web_search: None,
        ai_provider: None,
        sandbox_archivos: None,
        dominio: None,
        todo: None,
        plan: None,
        navegador: None,
        conversacion_id: uuid::Uuid::nil(),
        tx_eventos: None,
    }
}

/* --- NL→cron puro (determinista, sin reloj ni proveedor) --- */

#[test]
fn nl_lunes_a_las_9() {
    assert_eq!(
        frase_a_cron("cada lunes a las 9").expect("válido"),
        "0 9 * * 1"
    );
    assert_eq!(
        frase_a_cron("los lunes a las 9").expect("válido"),
        "0 9 * * 1"
    );
    assert_eq!(
        frase_a_cron("todos los lunes a las 9:30").expect("válido"),
        "30 9 * * 1"
    );
}

#[test]
fn nl_sin_hora_usa_default_9() {
    assert_eq!(frase_a_cron("cada lunes").expect("válido"), "0 9 * * 1");
    assert_eq!(
        frase_a_cron("revisa el repo cada viernes").expect("válido"),
        "0 9 * * 5"
    );
}

#[test]
fn nl_diario_y_resto_de_semana() {
    assert_eq!(frase_a_cron("diario a las 9").expect("válido"), "0 9 * * *");
    assert_eq!(
        frase_a_cron("todos los dias a las 8:15").expect("válido"),
        "15 8 * * *"
    );
    assert_eq!(
        frase_a_cron("cada domingo a las 9").expect("válido"),
        "0 9 * * 0"
    );
}

#[test]
fn nl_intervalos_v1() {
    assert_eq!(frase_a_cron("cada hora").expect("válido"), "cada1h");
    assert_eq!(frase_a_cron("cada 2 horas").expect("válido"), "cada2h");
    assert_eq!(
        frase_a_cron("cada 30 minutos").expect("válido"),
        "cada30min"
    );
    assert_eq!(frase_a_cron("cada 3 dias").expect("válido"), "cada3d");
}

#[test]
fn nl_frases_invalidas_dan_error_explicito() {
    for frase in [
        "cuando quieras",
        "en un rato",
        "cada vez que se pueda",
        "",
        "a las 25:99",
    ] {
        let err = frase_a_cron(frase).expect_err("debe fallar");
        let msg = err.to_string();
        assert!(
            msg.contains("No entendí") || msg.contains("válido"),
            "error claro para '{frase}': {msg}"
        );
        assert!(
            msg.contains("cada lunes a las 9"),
            "el error lista los patrones soportados: {msg}"
        );
    }
}

/* --- Tool sobre el puerto (E2E determinista del checklist) --- */

#[tokio::test]
async fn e2e_cada_lunes_crea_tarea_con_cron_correcto() {
    let mock = Arc::new(ProgramadorMock::nuevo());
    let ctx = ctx_con_programador(mock.clone());
    let tool = ToolProgramarTarea::nuevo(mock.clone());

    let r = tool
        .ejecutar(
            &ctx,
            json!({
                "accion": "crear",
                "nombre": "revisar-repo",
                "prompt": "Revisa el repo en busca de cambios pendientes",
                "cuando": "cada lunes a las 9"
            }),
        )
        .await
        .expect("crear ok");
    assert!(r.ok);
    assert!(
        r.contenido.contains("programacion 'cron:0 9 * * 1@UTC'"),
        "la programación canónica tz-aware aparece en la respuesta: {}",
        r.contenido
    );

    let creadas = mock.creadas.lock().expect("lock");
    assert_eq!(creadas.len(), 1);
    let nueva = &creadas[0];
    assert_eq!(nueva.nombre, "revisar-repo");
    assert_eq!(nueva.cron_expr, "0 9 * * 1");
    assert_eq!(nueva.programacion, "cron:0 9 * * 1@UTC");
    assert_eq!(nueva.zona_horaria, "UTC");
    assert_eq!(nueva.tipo, "recurrente");
    assert!(
        nueva.proxima_ejecucion > Utc::now(),
        "la próxima ejecución queda en el futuro"
    );
}

#[tokio::test]
async fn e2e_crear_con_zona_guarda_programacion_en_zona() {
    let mock = Arc::new(ProgramadorMock::nuevo());
    let ctx = ctx_con_programador(mock.clone());
    let tool = ToolProgramarTarea::nuevo(mock.clone());

    let r = tool
        .ejecutar(
            &ctx,
            json!({
                "accion": "crear",
                "nombre": "diario-madrid",
                "prompt": "Resume el día",
                "cuando": "diario a las 9",
                "zona": "Europe/Madrid"
            }),
        )
        .await
        .expect("crear ok");
    assert!(r.ok);
    assert!(
        r.contenido.contains("@Europe/Madrid"),
        "la zona viaja en el texto canónico: {}",
        r.contenido
    );
    {
        let creadas = mock.creadas.lock().expect("lock");
        assert_eq!(creadas.len(), 1);
        assert_eq!(creadas[0].zona_horaria, "Europe/Madrid");
        assert!(creadas[0].programacion.ends_with("@Europe/Madrid"));
    }

    let listado = tool
        .ejecutar(&ctx, json!({"accion": "listar"}))
        .await
        .expect("listar");
    assert!(listado.contenido.contains("@Europe/Madrid"));

    let err = tool
        .ejecutar(
            &ctx,
            json!({
                "accion": "crear",
                "nombre": "mala-zona",
                "prompt": "x",
                "cuando": "diario a las 9",
                "zona": "No/Existe"
            }),
        )
        .await
        .expect_err("zona desconocida falla sin crear");
    assert!(err.to_string().contains("zona horaria desconocida"));
    assert_eq!(mock.creadas.lock().expect("lock").len(), 1);
}

#[tokio::test]
async fn tool_rechaza_frase_no_entendida_sin_crear() {
    let mock = Arc::new(ProgramadorMock::nuevo());
    let ctx = ctx_con_programador(mock.clone());
    let tool = ToolProgramarTarea::nuevo(mock.clone());

    let err = tool
        .ejecutar(
            &ctx,
            json!({
                "accion": "crear",
                "nombre": "raro",
                "prompt": "x",
                "cuando": "cuando el sol salga dos veces"
            }),
        )
        .await
        .expect_err("frase inválida falla");
    assert!(err.to_string().contains("No entendí"));
    let creadas = mock.creadas.lock().expect("lock");
    assert!(
        creadas.is_empty(),
        "una frase no entendida nunca crea una tarea (sin falsos positivos)"
    );
}

#[tokio::test]
async fn tool_lista_cancela_y_valida_id() {
    let mock = Arc::new(ProgramadorMock::nuevo());
    let ctx = ctx_con_programador(mock.clone());
    let tool = ToolProgramarTarea::nuevo(mock.clone());

    tool.ejecutar(
        &ctx,
        json!({
            "accion": "crear",
            "nombre": "backup",
            "prompt": "Haz backup",
            "cuando": "cada 2 horas"
        }),
    )
    .await
    .expect("crear");

    let listado = tool
        .ejecutar(&ctx, json!({"accion": "listar"}))
        .await
        .expect("listar");
    assert!(listado.contenido.contains("backup"));
    assert!(listado.contenido.contains("cada2h"));

    let cancelado = tool
        .ejecutar(
            &ctx,
            json!({"accion": "cancelar", "id": "00000000-0000-0000-0000-000000000001"}),
        )
        .await
        .expect("cancelar");
    assert!(cancelado.contenido.contains("cancelada"));

    let err = tool
        .ejecutar(&ctx, json!({"accion": "cancelar", "id": "no-es-un-uuid"}))
        .await
        .expect_err("id inválido");
    assert!(err.to_string().contains("id inválido"));

    let err = tool
        .ejecutar(
            &ctx,
            json!({"accion": "crear", "nombre": "x", "prompt": "p"}),
        )
        .await
        .expect_err("falta cuando");
    assert!(err.to_string().contains("cuando"));
}

#[test]
fn registro_fail_closed_solo_con_puerto() {
    let mut registry = AgentToolRegistry::new();
    assert!(
        !registry.ids().contains(&"programar_tarea"),
        "sin puerto la tool NO existe (fail-closed)"
    );
    registrar_tool_programar_tarea(&mut registry, Arc::new(ProgramadorMock::nuevo()));
    assert!(registry.ids().contains(&"programar_tarea"));
    assert!(
        registry.tiene_efecto("programar_tarea"),
        "crear/cancelar son efectos"
    );
}
