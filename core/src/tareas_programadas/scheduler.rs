//! Scheduler genérico de tareas programadas (plan 318A-13, H8/frontera §6.1).
//!
//! sentinel-disable-file sqlite-carga-N-consultas — `ciclo_scheduler` es una
//! cadena tomar→ejecutar→finalizar dependiente por tarea (gemela de
//! `cron::ejecutar_lista`), acotada con `tareas_pendientes(5)`; el orden
//! fail-fast es semántica anti-duplicado, no fan-out N+1. Seis markers de
//! statement taparían el flujo; se declara a nivel de fichero.
//!
//! Port agnóstico de `src/agent/scheduler.rs` de task: **sin SQL y sin
//! `AppState`** — toda la persistencia entra por [`AgentPersistence`]
//! (`tareas_*`); la lógica de reprogramación (cron v1) es pura y testeable.
//! El consumidor (task) implementa el puerto y aporta el runner que ejecuta
//! cada tarea como un turno de su runtime concreto.
//!
//! Semántica heredada de task (a prueba de reinicios): la ejecución marca
//! 'ejecutando' ANTES de llamar al runtime, así un crash no duplica — el
//! heartbeat vencido la vuelve a encolar, nunca se lanza dos veces el mismo
//! turno simultáneamente.

use chrono::{DateTime, Datelike, Timelike, Utc};
use std::future::Future;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::ports::{AgentPersistence, TareaProgramadaPendiente};

/// Heartbeat: una tarea en 'ejecutando' más vieja que esto se considera
/// interrumpida y vuelve a 'pendiente' (recuperación post-reinicio).
pub const HEARTBEAT_STALE: Duration = Duration::from_secs(10 * 60);

/// Worker del scheduler: loop cada `intervalo`. Se ejecuta en background desde
/// el binario del consumidor; los errores se loguean y el loop continúa
/// (nunca muere).
pub async fn correr_scheduler<E, R, Fut>(persistencia: &E, ejecutar_tarea: R, intervalo: Duration)
where
    E: AgentPersistence + ?Sized,
    R: Fn(TareaProgramadaPendiente, DateTime<Utc>) -> Fut,
    Fut: Future<Output = Result<String>>,
{
    let mut ticker = tokio::time::interval(intervalo);
    loop {
        ticker.tick().await;
        if let Err(error) = ciclo_scheduler(persistencia, &ejecutar_tarea, Utc::now()).await {
            tracing::warn!(%error, "ciclo del scheduler de tareas programadas falló");
        }
    }
}

/// Un ciclo: recuperar interrumpidas + ejecutar las que tocan. Devuelve el
/// número de tareas ejecutadas (para tests y observabilidad).
pub async fn ciclo_scheduler<E, R, Fut>(
    persistencia: &E,
    ejecutar_tarea: R,
    ahora: DateTime<Utc>,
) -> Result<u32>
where
    E: AgentPersistence + ?Sized,
    R: Fn(TareaProgramadaPendiente, DateTime<Utc>) -> Fut,
    Fut: Future<Output = Result<String>>,
{
    persistencia.tareas_recuperar_interrumpidas().await?;

    let tareas = persistencia.tareas_pendientes(5).await?;
    let mut ejecutadas = 0u32;
    for tarea in tareas {
        /* Marcar 'ejecutando' de forma atómica: si otra réplica la tomó
         * primero, `tarea_tomar` devuelve false y se salta (no duplica). */
        if !persistencia.tarea_tomar(tarea.id).await? {
            continue;
        }
        if ejecutar_una(persistencia, &ejecutar_tarea, &tarea, ahora).await? {
            ejecutadas += 1;
        }
    }
    Ok(ejecutadas)
}

/// Ejecuta una tarea ya tomada, la finaliza y la reprograma si corresponde.
/// Devuelve `true` si cuenta como ejecutada (la programación corrupta no).
async fn ejecutar_una<E, R, Fut>(
    persistencia: &E,
    ejecutar_tarea: &R,
    tarea: &TareaProgramadaPendiente,
    ahora: DateTime<Utc>,
) -> Result<bool>
where
    E: AgentPersistence + ?Sized,
    R: Fn(TareaProgramadaPendiente, DateTime<Utc>) -> Fut,
    Fut: Future<Output = Result<String>>,
{
    match ejecutar_tarea(tarea.clone(), ahora).await {
        Ok(resumen) => {
            tracing::info!(tarea = %tarea.id, nombre = %tarea.nombre, "tarea programada ejecutada");
            persistencia
                .tarea_finalizar(tarea.id, true, Some(&resumen))
                .await?;
            let ProximaTarea::Reprogramar(proxima) =
                proxima_tras_ejecutar(persistencia, tarea, ahora).await?
            else {
                return Ok(false);
            };
            persistencia
                .tarea_reprogramar(tarea.id, tarea.user_id, proxima)
                .await?;
            Ok(true)
        }
        Err(error) => {
            tracing::warn!(tarea = %tarea.id, nombre = %tarea.nombre, %error, "tarea programada falló");
            persistencia
                .tarea_finalizar(tarea.id, false, Some(&format!("Error: {error}")))
                .await?;
            Ok(false)
        }
    }
}

/// Qué hacer con una tarea ya ejecutada según su próxima ejecución.
enum ProximaTarea {
    /// Reprogramar con esta próxima ejecución (`None` = no repite).
    Reprogramar(Option<DateTime<Utc>>),
    /// Programación corrupta: ya se finalizó como fallo y no se reprograma.
    Descartada,
}

/// [119A-6 F2] Reprogramación tz-aware desde `programacion`
/// (`ScheduleTarea::proxima`): `manual` y `una_vez` no repiten (None). Sin
/// `programacion` (fila legacy) se cae al `tipo` + `cron_expr` heredados. Una
/// programación corrupta NO aborta el ciclo (fail-closed por tarea: se
/// finaliza como fallo con el motivo y se sigue con las hermanas, igual que
/// `cron::ejecutar_lista`).
async fn proxima_tras_ejecutar<E: AgentPersistence + ?Sized>(
    persistencia: &E,
    tarea: &TareaProgramadaPendiente,
    ahora: DateTime<Utc>,
) -> Result<ProximaTarea> {
    let Some(texto) = tarea.programacion.as_deref() else {
        if tarea.tipo != "recurrente" {
            return Ok(ProximaTarea::Reprogramar(None));
        }
        let expr = tarea.cron_expr.as_deref().unwrap_or("diario");
        return Ok(ProximaTarea::Reprogramar(Some(proxima_ejecucion(
            expr, ahora,
        )?)));
    };
    let calculo = crate::tareas_programadas::schedule::ScheduleTarea::parse(texto)
        .and_then(|schedule| schedule.proxima(ahora));
    match calculo {
        Ok(proxima) => Ok(ProximaTarea::Reprogramar(proxima)),
        Err(e) => {
            let motivo = format!("programación inválida: '{texto}' ({e}; tarea no ejecutada)");
            persistencia
                .tarea_finalizar(tarea.id, false, Some(&motivo))
                .await?;
            Ok(ProximaTarea::Descartada)
        }
    }
}

/// Calcula la próxima ejecución para los formatos de cron_expr:
///
/// - v1 (heredado de task): `diario`, `cada{N}min`, `cada{N}h`, `cada{N}d`.
/// - v2 [318A-16 F6]: cron estándar de 5 campos, subconjunto
///   `M H * * DOW` (dom/mes solo `*`; dow `*` o 0-7, 0 y 7 = domingo) — el
///   formato que produce la traducción de lenguaje natural (hermes/grok).
pub fn proxima_ejecucion(expr: &str, desde: DateTime<Utc>) -> Result<DateTime<Utc>> {
    let expr = expr.trim().to_ascii_lowercase();
    if expr == "diario" {
        return Ok(desde + chrono::Duration::days(1));
    }
    if let Some(resto) = expr.strip_prefix("cada") {
        let (numero, unidad) = parse_cantidad_unidad(resto)?;
        let duracion = match unidad.as_str() {
            "min" => chrono::Duration::minutes(numero),
            "h" => chrono::Duration::hours(numero),
            "d" => chrono::Duration::days(numero),
            _ => return Err(Error::Validacion(format!("Unidad cron inválida: {unidad}"))),
        };
        return Ok(desde + duracion);
    }
    /* v2: una expresión que arranca con dígito o `*` es cron estándar. */
    if expr.starts_with('*') || expr.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return proxima_cron_v2(&expr, desde);
    }
    Err(Error::Validacion(format!(
        "cron_expr no soportado: {expr} (use diario, cadaNmin, cadaNh, cadaNd o 'M H * * DOW')"
    )))
}

/// Valida un cron v2 `M H * * DOW` sin calcular nada (para `ScheduleTarea`
/// y el CLI: fail-closed en creación, no en el tick).
pub fn validar_cron_v2(expr: &str) -> Result<()> {
    let expr = expr.trim().to_ascii_lowercase();
    let campos: Vec<&str> = expr.split_whitespace().collect();
    if campos.len() != 5 {
        return Err(Error::Validacion(format!(
            "cron v2 inválido: '{expr}' — se esperan 5 campos 'M H * * DOW'"
        )));
    }
    if campos[2] != "*" || campos[3] != "*" {
        return Err(Error::Validacion(format!(
            "cron v2 inválido: '{expr}' — el subconjunto v1 soporta solo día-de-semana (dom y mes deben ser '*')"
        )));
    }
    parse_campo_minuto(campos[0])?;
    parse_campo_hora(campos[1])?;
    parse_conjunto_dow(campos[4])?;
    Ok(())
}

/// Valida un intervalo `cada{N}min|h|d` (`N >= 1`; granularidad mínima 1 min,
/// ver C6 del plan 119A-6: el tick del daemon corre cada minuto).
pub fn validar_intervalo(expr: &str) -> Result<()> {
    let expr = expr.trim().to_ascii_lowercase();
    let Some(resto) = expr.strip_prefix("cada") else {
        return Err(Error::Validacion(format!(
            "intervalo inválido: '{expr}' (usa 'cada<N>min|h|d', p. ej. 'cada2h')"
        )));
    };
    let (numero, unidad) = parse_cantidad_unidad(resto)?;
    match unidad.as_str() {
        "min" | "h" | "d" => Ok(()),
        _ => Err(Error::Validacion(format!(
            "Unidad cron inválida: {unidad} (usa min, h o d; N={numero})"
        ))),
    }
}

/// Próxima ocurrencia de un cron v2 `M H * * DOW` estrictamente posterior a
/// `desde`, evaluando minuto/hora/día-de-semana con `local_de` (instante UTC
/// → `(minuto, hora, día de semana 0=domingo)`). Búsqueda minuto a minuto con
/// horizonte de 8 días (una tarea semanal siempre cae dentro); si no encaja,
/// error claro en vez de silencio.
fn proxima_cron_v2_con<F>(expr: &str, desde: DateTime<Utc>, local_de: F) -> Result<DateTime<Utc>>
where
    F: Fn(DateTime<Utc>) -> Result<(u32, u32, u32)>,
{
    let expr = expr.trim().to_ascii_lowercase();
    let campos: Vec<&str> = expr.split_whitespace().collect();
    if campos.len() != 5 {
        return Err(Error::Validacion(format!(
            "cron v2 inválido: '{expr}' — se esperan 5 campos 'M H * * DOW'"
        )));
    }
    let (minuto, hora, dom, mes, dow) = (campos[0], campos[1], campos[2], campos[3], campos[4]);
    if dom != "*" || mes != "*" {
        return Err(Error::Validacion(format!(
            "cron v2 inválido: '{expr}' — el subconjunto v1 soporta solo día-de-semana (dom y mes deben ser '*')"
        )));
    }
    let min = parse_campo_minuto(minuto)?;
    let hor = parse_campo_hora(hora)?;
    let dows = parse_conjunto_dow(dow)?;

    let mut candidato = desde + chrono::Duration::seconds(60);
    /* 8 días × 24 h × 60 min: cota superior para cualquier dow fijo. */
    let horizonte_minutos: u32 = 8 * 24 * 60;
    for _ in 0..horizonte_minutos {
        let (m, h, dia_semana) = local_de(candidato)?;
        let coincide = min.is_none_or(|v| m == v)
            && hor.is_none_or(|v| h == v)
            && dows.as_ref().is_none_or(|ds| ds.contains(&dia_semana));
        if coincide {
            return Ok(candidato);
        }
        candidato += chrono::Duration::seconds(60);
    }
    Err(Error::Validacion(format!(
        "cron v2 sin ocurrencia en el horizonte de 8 días: '{expr}'"
    )))
}

/// Próxima ocurrencia de un cron v2 en una zona `chrono` (genérica; la usa
/// `proxima_ejecucion` con UTC y sirve a cualquier `TimeZone` de chrono).
///
/// [119A-6 F2] `DOW` admite `*`, un día (`0`-`7`, 0 y 7 = domingo), rangos
/// (`1-5`) y listas (`1,3,5` o mezcla `1-3,5`).
pub fn proxima_cron_v2<Tz: chrono::TimeZone>(
    expr: &str,
    desde: DateTime<Tz>,
) -> Result<DateTime<Tz>> {
    let zona = desde.timezone();
    let utc = proxima_cron_v2_con(expr, desde.with_timezone(&Utc), |instante| {
        let local = instante.with_timezone(&zona);
        Ok((
            local.minute(),
            local.hour(),
            local.weekday().num_days_from_sunday(),
        ))
    })?;
    Ok(utc.with_timezone(&zona))
}

/// Próxima ocurrencia de un cron v2 en una zona IANA de `jiff` (la que usa
/// `ScheduleTarea`): el cálculo avanza sobre instantes UTC y la hora local
/// sale de la tzdb, así el DST se respeta sin tablas estáticas en el binario.
pub fn proxima_cron_v2_en_zona(
    expr: &str,
    desde: DateTime<Utc>,
    zona: &jiff::tz::TimeZone,
) -> Result<DateTime<Utc>> {
    proxima_cron_v2_con(expr, desde, |instante| {
        let ts = jiff::Timestamp::new(
            instante.timestamp(),
            i32::try_from(instante.timestamp_subsec_nanos()).unwrap_or(0),
        )
        .map_err(|e| Error::Validacion(format!("instante fuera de rango: {e}")))?;
        let local = zona.to_datetime(ts);
        Ok((
            u32::try_from(local.minute()).unwrap_or(0),
            u32::try_from(local.hour()).unwrap_or(0),
            u32::try_from(local.weekday().to_sunday_zero_offset()).unwrap_or(0),
        ))
    })
}

/// `M` (`*` o 0-59) como valor único opcional.
fn parse_campo_minuto(campo: &str) -> Result<Option<u32>> {
    parse_rango(campo, 59, "minuto").map(|v| v.and_then(|vs| vs.into_iter().next()))
}

/// `H` (`*` o 0-23) como valor único opcional.
fn parse_campo_hora(campo: &str) -> Result<Option<u32>> {
    parse_rango(campo, 23, "hora").map(|v| v.and_then(|vs| vs.into_iter().next()))
}

/// Conjunto de días de semana (`*` = todos; si no, lista de 0-6 con 7→0).
/// Acepta días sueltos, rangos `a-b` y listas `a,b,c` (o mezcla `1-3,5`).
fn parse_conjunto_dow(campo: &str) -> Result<Option<Vec<u32>>> {
    let dias = parse_rango(campo, 7, "dow")?;
    Ok(dias.map(|ds| ds.into_iter().map(|d| if d == 7 { 0 } else { d }).collect()))
}

fn parse_rango(campo: &str, max: u32, nombre: &str) -> Result<Option<Vec<u32>>> {
    if campo == "*" {
        return Ok(None);
    }
    let mut valores = Vec::new();
    for parte in campo.split(',') {
        let parte = parte.trim();
        if parte.is_empty() {
            return Err(Error::Validacion(format!(
                "cron v2 inválido: '{nombre}'='{campo}' (número, rango a-b o lista con comas)"
            )));
        }
        if let Some((ini_txt, fin_txt)) = parte.split_once('-') {
            let ini: u32 = ini_txt.trim().parse().map_err(|_| {
                Error::Validacion(format!(
                    "cron v2 inválido: '{nombre}'='{campo}' (número, rango a-b o lista con comas)"
                ))
            })?;
            let fin: u32 = fin_txt.trim().parse().map_err(|_| {
                Error::Validacion(format!(
                    "cron v2 inválido: '{nombre}'='{campo}' (número, rango a-b o lista con comas)"
                ))
            })?;
            if ini > fin || fin > max {
                return Err(Error::Validacion(format!(
                    "cron v2 inválido: '{nombre}'={parte} fuera de rango 0-{max}"
                )));
            }
            valores.extend(ini..=fin);
        } else {
            let valor: u32 = parte.parse().map_err(|_| {
                Error::Validacion(format!(
                    "cron v2 inválido: '{nombre}'='{campo}' (número, rango a-b o lista con comas)"
                ))
            })?;
            if valor > max {
                return Err(Error::Validacion(format!(
                    "cron v2 inválido: '{nombre}'={valor} fuera de rango 0-{max}"
                )));
            }
            valores.push(valor);
        }
    }
    valores.sort_unstable();
    valores.dedup();
    Ok(Some(valores))
}

fn parse_cantidad_unidad(resto: &str) -> Result<(i64, String)> {
    let i = resto
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(resto.len());
    let (num, unidad) = resto.split_at(i);
    let numero: i64 = num
        .parse()
        .map_err(|_| Error::Validacion("Cantidad cron inválida".into()))?;
    if numero <= 0 {
        return Err(Error::Validacion("Cantidad cron debe ser positiva".into()));
    }
    Ok((numero, unidad.to_string()))
}

#[cfg(test)]
#[path = "scheduler_pruebas.rs"]
mod tests;
