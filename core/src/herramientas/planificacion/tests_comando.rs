use super::*;
use crate::contrato_tests::PersistenciaMock;
use crate::evento::FlujoConsola;
use crate::ports::{ChunkConsola, InfoConsola, OrigenConsola, ResultadoEjecucionComando};
use std::sync::Mutex;
use uuid::Uuid;

/// Runner de pruebas: devuelve salida fija, registra lo ejecutado.
struct EjecutorMock {
    llamado: Mutex<Vec<String>>,
}

#[async_trait]
impl EjecutorComando for EjecutorMock {
    async fn ejecutar(&self, comando: &str, fondo: bool) -> Result<ResultadoEjecucionComando> {
        self.llamado.lock().unwrap().push(comando.to_string());
        Ok(ResultadoEjecucionComando {
            codigo_salida: Some(if fondo { 0 } else { 7 }),
            salida: if fondo {
                String::new()
            } else {
                "salida de prueba".into()
            },
            truncada: false,
            fondo,
            id_fondo: fondo.then(|| "f-1".to_string()),
            comando: comando.to_string(),
            id_ejecucion: "f-1".to_string(),
        })
    }
    /* Eco del id como un runner real (contrato de `ejecutar_en_vivo`):
     * la tool genera el id y el runner lo devuelve tal cual. */
    async fn ejecutar_en_vivo(
        &self,
        id: &str,
        comando: &str,
        _conversacion_id: Uuid,
        fondo: bool,
        _chunks: tokio::sync::mpsc::UnboundedSender<ChunkConsola>,
    ) -> Result<ResultadoEjecucionComando> {
        let mut r = self.ejecutar(comando, fondo).await?;
        r.id_fondo = fondo.then(|| id.to_string());
        r.id_ejecucion = id.to_string();
        Ok(r)
    }
    async fn estado(&self, _id: &str) -> Result<ResultadoEjecucionComando> {
        Ok(ResultadoEjecucionComando {
            codigo_salida: Some(0),
            salida: "hecho".into(),
            truncada: false,
            fondo: true,
            id_fondo: Some("f-1".to_string()),
            comando: String::new(),
            id_ejecucion: "f-1".to_string(),
        })
    }
    async fn matar(&self, _id: &str) -> Result<()> {
        Ok(())
    }
}

/// Runner que además bombea dos líneas en vivo antes de devolver.
struct EjecutorVivo {
    base: EjecutorMock,
}

#[async_trait]
impl EjecutorComando for EjecutorVivo {
    async fn ejecutar(&self, comando: &str, fondo: bool) -> Result<ResultadoEjecucionComando> {
        self.base.ejecutar(comando, fondo).await
    }
    async fn ejecutar_en_vivo(
        &self,
        id: &str,
        comando: &str,
        conversacion_id: Uuid,
        fondo: bool,
        chunks: tokio::sync::mpsc::UnboundedSender<ChunkConsola>,
    ) -> Result<ResultadoEjecucionComando> {
        let _ = chunks.send(ChunkConsola {
            flujo: FlujoConsola::Stdout,
            linea: "línea uno".into(),
        });
        let _ = chunks.send(ChunkConsola {
            flujo: FlujoConsola::Stderr,
            linea: "aviso dos".into(),
        });
        self.base.ejecutar_en_vivo(id, comando, conversacion_id, fondo, chunks).await
    }
    async fn estado(&self, id: &str) -> Result<ResultadoEjecucionComando> {
        self.base.estado(id).await
    }
    async fn matar(&self, id: &str) -> Result<()> {
        self.base.matar(id).await
    }
}

fn ctx<'a>(persistencia: &'a PersistenciaMock) -> AgentToolContext<'a> {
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
        conversacion_id: Uuid::new_v4(),
        tx_eventos: None,
    }
}

fn ctx_vivo<'a>(
    persistencia: &'a PersistenciaMock,
    tx: tokio::sync::mpsc::Sender<AgenteEvento>,
) -> AgentToolContext<'a> {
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
        conversacion_id: Uuid::new_v4(),
        tx_eventos: Some(tx),
    }
}

#[tokio::test]
async fn ejecuta_y_reporte_codigo() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorMock {
        llamado: Mutex::new(Vec::new()),
    });
    let tool = ToolComando {
        ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando>,
    };
    let r = tool
        .ejecutar(&ctx(&mock), json!({"comando": "cargo check"}))
        .await
        .unwrap();
    assert!(r.contenido.contains("código de salida: 7"));
    assert!(r.contenido.contains("salida de prueba"));
    assert!(r.resumen.contains("bajo"));
    assert_eq!(ejecutor.llamado.lock().unwrap().len(), 1);
}

/* [209A-1 F1] Streaming: con canal en el contexto, la ejecución
 * síncrona emite `ConsolaInicio` (comando verbatim) + chunks en orden y
 * devuelve `ConsolaFin` como evento_extra con el mismo id. */
#[tokio::test]
async fn sincrono_emite_inicio_chunks_y_fin_en_orden() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorVivo {
        base: EjecutorMock {
            llamado: Mutex::new(Vec::new()),
        },
    });
    let tool = ToolComando {
        ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando>,
    };
    let (tx, mut rx) = tokio::sync::mpsc::channel(32);
    let r = tool
        .ejecutar(
            &ctx_vivo(&mock, tx),
            json!({"comando": "cargo test --lib con banderas --largas para el verbatim"}),
        )
        .await
        .unwrap();
    let id = r.consola_id.clone().expect("consola_id");
    assert!(r.contenido.contains("código de salida: 7"));

    let mut eventos = Vec::new();
    while let Ok(ev) =
        tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await
    {
        let Some(ev) = ev else { break };
        eventos.push(ev);
        if eventos.len() >= 3 {
            break;
        }
    }
    assert_eq!(eventos.len(), 3, "eventos: {eventos:?}");
    match &eventos[0] {
        AgenteEvento::ConsolaInicio {
            id_ejecucion,
            comando,
            ..
        } => {
            assert_eq!(id_ejecucion, &id);
            assert_eq!(comando, "cargo test --lib con banderas --largas para el verbatim");
        }
        otro => panic!("primero debe ser inicio: {otro:?}"),
    }
    match &eventos[1] {
        AgenteEvento::ConsolaChunk {
            id_ejecucion,
            flujo,
            linea,
        } => {
            assert_eq!(id_ejecucion, &id);
            assert_eq!(*flujo, FlujoConsola::Stdout);
            assert_eq!(linea, "línea uno");
        }
        otro => panic!("segundo debe ser chunk stdout: {otro:?}"),
    }
    match &eventos[2] {
        AgenteEvento::ConsolaChunk {
            id_ejecucion,
            flujo,
            linea,
        } => {
            assert_eq!(id_ejecucion, &id);
            assert_eq!(*flujo, FlujoConsola::Stderr);
            assert_eq!(linea, "aviso dos");
        }
        otro => panic!("tercero debe ser chunk stderr: {otro:?}"),
    }
    match r.evento_extra {
        Some(AgenteEvento::ConsolaFin {
            id_ejecucion,
            codigo,
            ..
        }) => {
            assert_eq!(id_ejecucion, id);
            assert_eq!(codigo, Some(7));
        }
        otro => panic!("evento_extra debe ser fin: {otro:?}"),
    }
}

#[tokio::test]
async fn fondo_devuelve_id_y_status_lo_consulta() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorMock {
        llamado: Mutex::new(Vec::new()),
    });
    let tool = ToolComando {
        ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando>,
    };
    let r = tool
        .ejecutar(
            &ctx(&mock),
            json!({"comando": "cargo build", "fondo": true}),
        )
        .await
        .unwrap();
    /* El mock hace eco del id generado por la tool: el contenido muestra
     * ese mismo id y `consola_id` lo porta para el evento `ToolResult`. */
    let id = r.consola_id.clone().expect("fondo con consola_id");
    assert!(r.contenido.contains(&format!("[FONDO id={id}]")));
    assert!(r.evento_extra.is_none(), "en fondo no hay fin todavía");

    let status = ToolComandoStatus {
        ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando>,
    };
    let s = status
        .ejecutar(&ctx(&mock), json!({"id": "f-1"}))
        .await
        .unwrap();
    assert!(s.contenido.contains("terminado con código 0"));
}

#[tokio::test]
async fn argumentos_invalidos_dan_error() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorMock {
        llamado: Mutex::new(Vec::new()),
    });
    let tool = ToolComando {
        ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando>,
    };
    let err = tool.ejecutar(&ctx(&mock), json!({})).await.unwrap_err();
    assert!(err.to_string().contains("comando requerido"));
}

/* [318A-16 F3] Fail-closed de registro: `registrar_tools_comando` expone
 * `comando`, `comando_status` y `comando_matar`; el runtime solo la llama
 * cuando hay runner (`PuertosHarness.ejecutor_comando: Some`), así que sin
 * runner el modelo nunca ve la tool. */
#[test]
fn registrar_expone_herramientas_comando() {
    let mut registry = crate::tool::AgentToolRegistry::new();
    let ejecutor = Arc::new(EjecutorMock {
        llamado: Mutex::new(Vec::new()),
    }) as Arc<dyn EjecutorComando>;
    registrar_tools_comando(&mut registry, ejecutor);
    let schemas = registry.schemas_openai(None, "predeterminado");
    let nombres: Vec<&str> = schemas
        .iter()
        .filter_map(|s| {
            s["function"]["name"]
                .as_str()
                .or_else(|| s["name"].as_str())
        })
        .collect();
    assert!(nombres.contains(&"comando"), "nombres: {nombres:?}");
    assert!(nombres.contains(&"comando_status"));
    assert!(nombres.contains(&"comando_matar"));
    assert!(nombres.contains(&"comando_lista"), "nombres: {nombres:?}");
}

/// [209A-1 F2] Runner fijo: lista dada + fallo `Limite` opcional (tope).
struct EjecutorF2 {
    infos: Vec<InfoConsola>,
    limite: bool,
}

#[async_trait]
impl EjecutorComando for EjecutorF2 {
    async fn ejecutar(
        &self,
        comando: &str,
        fondo: bool,
    ) -> Result<ResultadoEjecucionComando> {
        Ok(ResultadoEjecucionComando {
            codigo_salida: Some(0),
            salida: String::new(),
            truncada: false,
            fondo,
            id_fondo: fondo.then(|| "x".to_string()),
            comando: comando.to_string(),
            id_ejecucion: "x".to_string(),
        })
    }
    async fn ejecutar_en_vivo(
        &self,
        _id: &str,
        comando: &str,
        _conversacion_id: Uuid,
        fondo: bool,
        _chunks: tokio::sync::mpsc::UnboundedSender<ChunkConsola>,
    ) -> Result<ResultadoEjecucionComando> {
        if self.limite {
            return Err(Error::Limite(
                "límite de consolas vivas alcanzado (4)".to_string(),
            ));
        }
        self.ejecutar(comando, fondo).await
    }
    async fn estado(&self, _id: &str) -> Result<ResultadoEjecucionComando> {
        self.ejecutar("", true).await
    }
    async fn matar(&self, _id: &str) -> Result<()> {
        Ok(())
    }
    async fn lista(&self) -> Result<Vec<InfoConsola>> {
        Ok(self.infos.clone())
    }
}

fn info_viva(id: &str) -> InfoConsola {
    InfoConsola {
        id_ejecucion: id.to_string(),
        comando: "cargo build".to_string(),
        conversacion_id: Uuid::nil(),
        viva: true,
        codigo_salida: None,
        bytes: 128,
        origen: OrigenConsola::Agente,
    }
}

fn info_hecha(id: &str) -> InfoConsola {
    InfoConsola {
        id_ejecucion: id.to_string(),
        comando: "cargo test".to_string(),
        conversacion_id: Uuid::nil(),
        viva: false,
        codigo_salida: Some(0),
        bytes: 512,
        origen: OrigenConsola::Agente,
    }
}

#[tokio::test]
async fn lista_muestra_vivas_y_hechas() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorF2 {
        infos: vec![info_viva("v-1"), info_hecha("h-1")],
        limite: false,
    });
    let tool = ToolComandoLista {
        ejecutor: ejecutor as Arc<dyn EjecutorComando>,
    };
    let r = tool.ejecutar(&ctx(&mock), json!({})).await.unwrap();
    assert!(r.ok);
    assert!(
        r.contenido.contains("VIVA id=v-1"),
        "contenido: {}",
        r.contenido
    );
    assert!(
        r.contenido.contains("hecha id=h-1 código=0"),
        "contenido: {}",
        r.contenido
    );
}

#[tokio::test]
async fn lista_vacia_dice_sin_consolas() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorF2 {
        infos: Vec::new(),
        limite: false,
    });
    let tool = ToolComandoLista {
        ejecutor: ejecutor as Arc<dyn EjecutorComando>,
    };
    let r = tool.ejecutar(&ctx(&mock), json!({})).await.unwrap();
    assert!(r.ok);
    assert!(r.contenido.contains("sin consolas"), "contenido: {}", r.contenido);
}

#[tokio::test]
async fn tope_de_vivas_da_ok_false_con_via_de_escape() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorF2 {
        infos: Vec::new(),
        limite: true,
    });
    let tool = ToolComando {
        ejecutor: ejecutor as Arc<dyn EjecutorComando>,
    };
    let r = tool
        .ejecutar(
            &ctx(&mock),
            json!({"comando": "cargo build", "fondo": true}),
        )
        .await
        .unwrap();
    assert!(!r.ok, "el tope no es éxito: {}", r.contenido);
    assert!(r.contenido.contains("comando_lista"), "contenido: {}", r.contenido);
    assert!(r.consola_id.is_none(), "sin consola que seguir");
    assert!(r.evento_extra.is_none(), "sin fin que emitir");
}

/* [219A-5 F0] Dedup: relanzar el mismo fondo en la misma conversación
 * reutiliza la viva en vez de engendrar un duplicado (turno 9264ab4c:
 * doble `ping -n 25` fondo:true con 2 s de diferencia → 2 consolas).
 * En otra conversación sí lanza (el runner devuelve su propio id). */
#[tokio::test]
async fn fondo_duplicado_reutiliza_viva_misma_conversacion() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorF2 {
        infos: vec![info_viva("v-1")],
        limite: false,
    });
    let tool = ToolComando {
        ejecutor: ejecutor as Arc<dyn EjecutorComando>,
    };
    let mut c = ctx(&mock);
    c.conversacion_id = Uuid::nil();
    let r = tool
        .ejecutar(&c, json!({"comando": "cargo build", "fondo": true}))
        .await
        .unwrap();
    assert!(r.ok);
    assert!(
        r.contenido.contains("Ya en curso"),
        "contenido: {}",
        r.contenido
    );
    assert_eq!(r.consola_id.as_deref(), Some("v-1"));

    let c2 = ctx(&mock);
    let r2 = tool
        .ejecutar(&c2, json!({"comando": "cargo build", "fondo": true}))
        .await
        .unwrap();
    assert!(
        r2.consola_id.as_deref() != Some("v-1"),
        "otra conversación sí lanza: {}",
        r2.contenido
    );
}

/// [V69] Runner con salida larga: la tool comprime a 4 KB con cabeza, cola y errores.
struct EjecutorLargo;

#[async_trait]
impl EjecutorComando for EjecutorLargo {
    async fn ejecutar(&self, comando: &str, _fondo: bool) -> Result<ResultadoEjecucionComando> {
        Ok(resultado_largo(comando))
    }
    async fn ejecutar_en_vivo(
        &self,
        id: &str,
        comando: &str,
        _conversacion_id: Uuid,
        _fondo: bool,
        _chunks: tokio::sync::mpsc::UnboundedSender<ChunkConsola>,
    ) -> Result<ResultadoEjecucionComando> {
        let mut r = self.ejecutar(comando, false).await?;
        r.id_ejecucion = id.to_string();
        Ok(r)
    }
    async fn estado(&self, _id: &str) -> Result<ResultadoEjecucionComando> {
        Err(Error::Validacion("sin estado".into()))
    }
    async fn matar(&self, _id: &str) -> Result<()> {
        Ok(())
    }
}

fn resultado_largo(comando: &str) -> ResultadoEjecucionComando {
    let mut salida = String::from("inicio de la salida\n");
    for i in 0..300 {
        salida.push_str(&format!("ruido {i}\n"));
    }
    salida.push_str("error[E0308]: tipos incompatibles\n");
    for i in 300..600 {
        salida.push_str(&format!("ruido {i}\n"));
    }
    salida.push_str("FAILED (failures=1)\n");
    ResultadoEjecucionComando {
        codigo_salida: Some(1),
        salida,
        truncada: false,
        fondo: false,
        id_fondo: None,
        comando: comando.to_string(),
        id_ejecucion: "x".into(),
    }
}

#[tokio::test]
async fn v69_salida_larga_se_comprime_con_cabeza_cola_y_errores() {
    let mock = PersistenciaMock::default();
    let tool = ToolComando {
        ejecutor: Arc::new(EjecutorLargo) as Arc<dyn EjecutorComando>,
    };
    let r = tool
        .ejecutar(&ctx(&mock), json!({"comando": "prueba"}))
        .await
        .unwrap();
    assert!(r.contenido.contains("inicio de la salida"), "{}", r.contenido);
    assert!(r.contenido.contains("error[E0308]"), "{}", r.contenido);
    assert!(r.contenido.contains("FAILED (failures=1)"), "{}", r.contenido);
    assert!(r.contenido.contains("salida comprimida a 4 KB"), "{}", r.contenido);
    assert!(r.contenido.len() < 5 * 1024, "largo {}", r.contenido.len());
}

/* [V108] Cadenas `a && b`: el riesgo se clasifica paso a paso (un crítico
 * escondido tras `&&` da `comando:critico`) y el fondo no admite cadenas. */
#[test]
fn v108_cadena_clasifica_el_riesgo_maximo_por_paso() {
    assert_eq!(
        crate::politica::regla::clasificar_comando_llamada(&json!({"comando": "cargo test && rm -rf /"})),
        Some(("comando:critico".to_string(), "**".to_string()))
    );
    assert_eq!(
        crate::politica::regla::clasificar_comando_llamada(&json!({"comando": "git status"})),
        Some(("comando:seguro".to_string(), "**".to_string()))
    );
}

#[tokio::test]
async fn v108_comando_fondo_rechaza_cadena_y_primer_plano_la_envia() {
    let mock = PersistenciaMock::default();
    let ejecutor = Arc::new(EjecutorMock { llamado: Mutex::new(Vec::new()) });
    let tool = ToolComando { ejecutor: Arc::clone(&ejecutor) as Arc<dyn EjecutorComando> };
    let r = tool
        .ejecutar(&ctx(&mock), json!({"comando": "echo uno && echo dos", "fondo": true}))
        .await
        .unwrap();
    assert!(!r.ok, "fondo con cadena debe rechazarse");
    assert!(r.contenido.contains("fondo=true no admite cadenas"), "{}", r.contenido);
    assert!(ejecutor.llamado.lock().unwrap().is_empty(), "no debe lanzar nada");
    let r = tool
        .ejecutar(&ctx(&mock), json!({"comando": "echo uno && echo dos"}))
        .await
        .unwrap();
    assert!(r.ok);
    assert_eq!(ejecutor.llamado.lock().unwrap().as_slice(), ["echo uno && echo dos"]);
}
