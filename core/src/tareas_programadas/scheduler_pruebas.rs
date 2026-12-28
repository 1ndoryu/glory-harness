//! Pruebas de `scheduler` (separadas de `scheduler.rs` para que el
//! archivo de código quede bajo el tope de 450 líneas efectivas).

use super::*;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

use crate::error::Result as CoreResult;

/// Runner falso: registra las ejecuciones y devuelve el resumen o el
/// error configurado, sin tocar ningún LLM.
fn runner_falso(
    fallar: bool,
    ejecuciones: Arc<AtomicUsize>,
) -> impl Fn(
    TareaProgramadaPendiente,
    DateTime<Utc>,
) -> std::pin::Pin<Box<dyn Future<Output = CoreResult<String>> + Send>> {
    move |tarea, _ahora| {
        let contador = ejecuciones.clone();
        Box::pin(async move {
            contador.fetch_add(1, Ordering::SeqCst);
            if fallar {
                Err(Error::Proveedor {
                    detalle: "proveedor caído".into(),
                    causa: None,
                })
            } else {
                Ok(format!("Tarea '{}' ejecutada", tarea.nombre))
            }
        })
    }
}

fn tarea_pendiente(nombre: &str, tipo: &str, cron: Option<&str>) -> TareaProgramadaPendiente {
    TareaProgramadaPendiente {
        id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        nombre: nombre.into(),
        prompt: "haz algo".into(),
        tipo: tipo.into(),
        cron_expr: cron.map(str::to_string),
        programacion: None,
    }
}

/// Persistencia que registra las llamadas del scheduler en memoria.
#[derive(Default)]
struct PersistenciaScheduler {
    tomadas: Mutex<Vec<Uuid>>,
    tomadas_fallan: Mutex<Vec<Uuid>>,
    finalizadas: Mutex<Vec<(Uuid, bool, String)>>,
    reprogramadas: Mutex<Vec<(Uuid, Option<DateTime<Utc>>)>>,
    tareas: Mutex<Vec<TareaProgramadaPendiente>>,
}

#[async_trait::async_trait]
impl crate::ports::PersistenciaTurnos for PersistenciaScheduler {
    async fn guardar_turno(&self, _t: &crate::ports::TurnoPersistido) -> CoreResult<()> {
        Ok(())
    }
    async fn finalizar_turno(
        &self,
        _id: Uuid,
        _estado: &str,
        _resumen: Option<&str>,
    ) -> CoreResult<()> {
        Ok(())
    }
    async fn guardar_mensaje(&self, _m: &crate::ports::MensajePersistido) -> CoreResult<()> {
        Ok(())
    }
    async fn listar_mensajes(
        &self,
        _c: Uuid,
    ) -> CoreResult<Vec<crate::ports::MensajePersistido>> {
        Ok(Vec::new())
    }
    async fn conversacion_tocar(&self, _c: Uuid) -> CoreResult<()> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl crate::ports::PersistenciaAuditoria for PersistenciaScheduler {
    async fn registrar_accion(&self, _a: &crate::ports::AccionAuditable) -> CoreResult<()> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl crate::ports::PersistenciaMemoria for PersistenciaScheduler {
    async fn memoria_listar(
        &self,
        _u: Uuid,
        _a: crate::ports::AmbitoMemoria,
    ) -> CoreResult<Vec<crate::ports::MemoriaEntrada>> {
        Ok(Vec::new())
    }
    async fn memoria_upsert(
        &self,
        _u: Uuid,
        _a: crate::ports::AmbitoMemoria,
        _e: &crate::ports::MemoriaEntrada,
    ) -> CoreResult<()> {
        Ok(())
    }
    async fn memoria_borrar(
        &self,
        _u: Uuid,
        _a: crate::ports::AmbitoMemoria,
        _c: &str,
    ) -> CoreResult<()> {
        Ok(())
    }
}

#[async_trait::async_trait]
impl crate::ports::PersistenciaSkills for PersistenciaScheduler {
    async fn skills_listar(&self, _u: Uuid) -> CoreResult<Vec<crate::ports::SkillEntrada>> {
        Ok(Vec::new())
    }
}

#[async_trait::async_trait]
impl crate::ports::ColaTareas for PersistenciaScheduler {
    async fn tareas_recuperar_interrumpidas(&self) -> CoreResult<u64> {
        Ok(0)
    }
    async fn tareas_pendientes(
        &self,
        _limite: u32,
    ) -> CoreResult<Vec<TareaProgramadaPendiente>> {
        Ok(self.tareas.lock().expect("lock").clone())
    }
    async fn tarea_tomar(&self, id: Uuid) -> CoreResult<bool> {
        let falla = self.tomadas_fallan.lock().expect("lock").contains(&id);
        if !falla {
            self.tomadas.lock().expect("lock").push(id);
        }
        Ok(!falla)
    }
    async fn tarea_finalizar(
        &self,
        id: Uuid,
        ok: bool,
        resumen: Option<&str>,
    ) -> CoreResult<()> {
        self.finalizadas.lock().expect("lock").push((
            id,
            ok,
            resumen.unwrap_or_default().to_string(),
        ));
        Ok(())
    }
    async fn tarea_reprogramar(
        &self,
        id: Uuid,
        _user_id: Uuid,
        proxima: Option<DateTime<Utc>>,
    ) -> CoreResult<()> {
        self.reprogramadas.lock().expect("lock").push((id, proxima));
        Ok(())
    }
}

/// [139A-8 F4/S3] Compuesto vacío: el doble no declara capacidades S4.
impl AgentPersistence for PersistenciaScheduler {}

#[test]
fn cron_diario_avanza_un_dia() {
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_ejecucion("diario", desde).expect("válido");
    assert_eq!(prox, desde + chrono::Duration::days(1));
}

#[test]
fn cron_cada_horas() {
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    assert_eq!(
        proxima_ejecucion("cada2h", desde).expect("válido"),
        desde + chrono::Duration::hours(2)
    );
    assert_eq!(
        proxima_ejecucion("cada30min", desde).expect("válido"),
        desde + chrono::Duration::minutes(30)
    );
    assert_eq!(
        proxima_ejecucion("cada3d", desde).expect("válido"),
        desde + chrono::Duration::days(3)
    );
}

#[test]
fn cron_invalido_rechazado() {
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    /* Campo fuera de rango. */
    assert!(proxima_ejecucion("61 9 * * *", desde).is_err());
    /* Subconjunto v2: dom/mes deben ser '*'. */
    assert!(proxima_ejecucion("0 9 1 * *", desde).is_err());
    /* Demasiados campos. */
    assert!(proxima_ejecucion("0 9 * * 1 2026", desde).is_err());
    assert!(proxima_ejecucion("cada0h", desde).is_err());
    assert!(proxima_ejecucion("semanal", desde).is_err());
}

#[test]
fn cron_v2_diario_a_las_9() {
    /* Domingo 2026-08-30 10:00 → lunes 31 a las 09:00. */
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_ejecucion("0 9 * * *", desde).expect("válido");
    assert_eq!(
        prox,
        desde
            .date_naive()
            .succ_opt()
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap()
            .and_utc()
    );
}

#[test]
fn cron_v2_semanal_lunes() {
    /* Domingo 2026-08-30 10:00 → lunes 31 a las 09:00 (dow 1). */
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_ejecucion("0 9 * * 1", desde).expect("válido");
    assert_eq!(prox.weekday().num_days_from_sunday(), 1);
    assert_eq!((prox.hour(), prox.minute()), (9, 0));
    assert!(prox > desde);
}

#[test]
fn cron_v2_si_el_dia_ya_paso_espera_semana() {
    /* Lunes 2026-08-31 10:00 → el próximo lunes 09:00 cae el 07-09. */
    let desde = DateTime::parse_from_rfc3339("2026-08-31T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_ejecucion("0 9 * * 1", desde).expect("válido");
    let esperado = chrono::NaiveDate::from_ymd_opt(2026, 9, 7)
        .unwrap()
        .and_hms_opt(9, 0, 0)
        .unwrap()
        .and_utc();
    assert_eq!(prox, esperado);
}

#[test]
fn cron_v2_domingo_dow_0_y_7() {
    let desde = DateTime::parse_from_rfc3339("2026-08-31T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_ejecucion("0 9 * * 0", desde).expect("válido");
    assert_eq!(prox.weekday().num_days_from_sunday(), 0);
    let prox7 = proxima_ejecucion("0 9 * * 7", desde).expect("válido");
    assert_eq!(prox, prox7, "0 y 7 son ambos domingo");
}

#[test]
fn cron_v2_hora_y_minuto_sin_dow() {
    let desde = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    /* 30 14 * * *: la primera ocurrencia es hoy 14:30. */
    let prox = proxima_ejecucion("30 14 * * *", desde).expect("válido");
    assert_eq!((prox.hour(), prox.minute()), (14, 30));
    assert_eq!(prox.date_naive(), desde.date_naive());
}

#[test]
fn cron_v2_en_zona_respeta_dst() {
    let zona = jiff::tz::TimeZone::get("Europe/Madrid").expect("zona");
    let verano = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox = proxima_cron_v2_en_zona("0 9 * * *", verano, &zona).expect("válido");
    assert_eq!(
        prox,
        chrono::NaiveDate::from_ymd_opt(2026, 8, 31)
            .unwrap()
            .and_hms_opt(7, 0, 0)
            .unwrap()
            .and_utc(),
        "09:00 en Madrid (CEST, +2) son las 07:00 UTC"
    );
    let invierno = DateTime::parse_from_rfc3339("2026-11-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let prox_inv = proxima_cron_v2_en_zona("0 9 * * *", invierno, &zona).expect("válido");
    assert_eq!(
        prox_inv,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 1)
            .unwrap()
            .and_hms_opt(8, 0, 0)
            .unwrap()
            .and_utc(),
        "09:00 en Madrid (CET, +1) son las 08:00 UTC"
    );
}

#[tokio::test]
async fn ciclo_ejecuta_recurrente_y_reprograma() {
    let ahora = chrono::Utc::now();
    let tarea = tarea_pendiente("resumen", "recurrente", Some("diario"));
    let persistencia = PersistenciaScheduler::default();
    persistencia
        .tareas
        .lock()
        .expect("lock")
        .push(tarea.clone());
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    let n = ciclo_scheduler(
        &persistencia,
        runner_falso(false, ejecuciones.clone()),
        ahora,
    )
    .await
    .expect("ciclo ok");

    assert_eq!(n, 1);
    assert_eq!(ejecuciones.load(Ordering::SeqCst), 1);
    assert_eq!(
        persistencia.tomadas.lock().expect("lock").clone(),
        vec![tarea.id]
    );
    let finalizadas = persistencia.finalizadas.lock().expect("lock").clone();
    assert_eq!(finalizadas.len(), 1);
    assert_eq!(finalizadas[0].0, tarea.id);
    assert!(finalizadas[0].1, "se finaliza como completada");
    let reprogramadas = persistencia.reprogramadas.lock().expect("lock").clone();
    assert_eq!(reprogramadas.len(), 1);
    assert_eq!(
        reprogramadas[0].1,
        Some(ahora + chrono::Duration::days(1)),
        "recurrente diario reprograma +1 día"
    );
}

#[tokio::test]
async fn ciclo_una_vez_no_reprograma() {
    let ahora = chrono::Utc::now();
    let tarea = tarea_pendiente("limpiar", "una_vez", None);
    let persistencia = PersistenciaScheduler::default();
    persistencia.tareas.lock().expect("lock").push(tarea);
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    ciclo_scheduler(&persistencia, runner_falso(false, ejecuciones), ahora)
        .await
        .expect("ciclo ok");

    let reprogramadas = persistencia.reprogramadas.lock().expect("lock").clone();
    assert_eq!(reprogramadas.len(), 1);
    assert_eq!(reprogramadas[0].1, None, "una_vez queda desprogramada");
}

#[tokio::test]
async fn ciclo_fallo_marca_fallida_y_no_reprograma() {
    let ahora = chrono::Utc::now();
    let tarea = tarea_pendiente("resumen", "recurrente", Some("cada2h"));
    let persistencia = PersistenciaScheduler::default();
    persistencia
        .tareas
        .lock()
        .expect("lock")
        .push(tarea.clone());
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    let n = ciclo_scheduler(
        &persistencia,
        runner_falso(true, ejecuciones.clone()),
        ahora,
    )
    .await
    .expect("ciclo no aborta por fallo de una tarea");

    assert_eq!(n, 0);
    assert_eq!(ejecuciones.load(Ordering::SeqCst), 1, "el runner se llamó");
    let finalizadas = persistencia.finalizadas.lock().expect("lock").clone();
    assert_eq!(finalizadas.len(), 1);
    assert!(!finalizadas[0].1, "fallida");
    assert!(finalizadas[0].2.contains("Error:"));
    assert!(
        persistencia.reprogramadas.lock().expect("lock").is_empty(),
        "una tarea fallida no se reprograma"
    );
}

#[tokio::test]
async fn ciclo_salta_tarea_tomada_por_otra_replica() {
    let ahora = chrono::Utc::now();
    let tarea = tarea_pendiente("resumen", "recurrente", Some("diario"));
    let persistencia = PersistenciaScheduler::default();
    persistencia
        .tomadas_fallan
        .lock()
        .expect("lock")
        .push(tarea.id);
    persistencia.tareas.lock().expect("lock").push(tarea);
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    let n = ciclo_scheduler(
        &persistencia,
        runner_falso(false, ejecuciones.clone()),
        ahora,
    )
    .await
    .expect("ciclo ok");

    assert_eq!(n, 0);
    assert_eq!(
        ejecuciones.load(Ordering::SeqCst),
        0,
        "si otra réplica la tomó no se ejecuta"
    );
    assert!(
        persistencia.finalizadas.lock().expect("lock").is_empty(),
        "ni se finaliza"
    );
}

#[tokio::test]
async fn ciclo_programacion_tz_aware_reprograma_en_zona() {
    use crate::tareas_programadas::schedule::ScheduleTarea;
    // Domingo 2026-08-30 10:00 UTC; diario 09:00 Madrid (CEST) = 07:00 UTC
    // del día siguiente.
    let ahora = DateTime::parse_from_rfc3339("2026-08-30T10:00:00Z")
        .expect("fecha")
        .with_timezone(&chrono::Utc);
    let schedule =
        ScheduleTarea::parse("diario:0 9@Europe/Madrid").expect("schedule válido");
    let mut tarea = tarea_pendiente("resumen", "recurrente", Some("0 9 * * *"));
    tarea.programacion = Some(schedule.texto());
    let persistencia = PersistenciaScheduler::default();
    persistencia
        .tareas
        .lock()
        .expect("lock")
        .push(tarea.clone());
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    ciclo_scheduler(
        &persistencia,
        runner_falso(false, ejecuciones),
        ahora,
    )
    .await
    .expect("ciclo ok");

    let reprogramadas = persistencia.reprogramadas.lock().expect("lock").clone();
    assert_eq!(reprogramadas.len(), 1);
    let esperada = chrono::NaiveDate::from_ymd_opt(2026, 8, 31)
        .unwrap()
        .and_hms_opt(7, 0, 0)
        .unwrap()
        .and_utc();
    assert_eq!(
        reprogramadas[0].1,
        Some(esperada),
        "la próxima se calcula en la zona de la tarea (09:00 Madrid = 07:00 UTC)"
    );
}

#[tokio::test]
async fn ciclo_manual_con_programacion_no_reprograma() {
    use crate::tareas_programadas::schedule::ScheduleTarea;
    let ahora = chrono::Utc::now();
    let mut tarea = tarea_pendiente("manual", "manual", None);
    tarea.programacion = Some(
        ScheduleTarea::parse("manual@UTC")
            .expect("válido")
            .texto(),
    );
    let persistencia = PersistenciaScheduler::default();
    persistencia.tareas.lock().expect("lock").push(tarea);
    let ejecuciones = Arc::new(AtomicUsize::new(0));

    ciclo_scheduler(&persistencia, runner_falso(false, ejecuciones), ahora)
        .await
        .expect("ciclo ok");

    let reprogramadas = persistencia.reprogramadas.lock().expect("lock").clone();
    assert_eq!(reprogramadas.len(), 1);
    assert_eq!(reprogramadas[0].1, None, "manual nunca vence sola");
}
