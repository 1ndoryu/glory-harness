//! [059A-S3] Auditoría y telemetría del turno: persistencia vía el puerto
//! `AgentPersistence` (R3: nunca SQL en el núcleo) y el evento de cierre
//! con agregados F0 antes de `Done`.

use tokio::sync::mpsc::Sender;
use uuid::Uuid;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::ports::{MensajePersistido, TurnoPersistido};
use crate::telemetria::{construir_evento, motivo_cierre, TelemetriaTurno};

use super::EstadoTurno;
use crate::nucleo::runtime::{mensajes_usuario_resumen, AgentRuntime};

impl EstadoTurno {
    /// [129A-1] Conserva el pensamiento de una llamada LLM para persistirlo
    /// como fila `reasoning` al cerrar el turno. Vacío = sin summary.
    pub(crate) fn guardar_razonamiento(&mut self, razonamiento: String) {
        if !razonamiento.trim().is_empty() {
            self.razonamientos.push(razonamiento);
        }
    }
}

impl AgentRuntime {
    /// [059A-S3] Auditoría del turno (R3: siempre por el puerto, nunca SQL
    /// propio): guarda el registro del turno con estado "ok". Los 8
    /// parámetros son el contexto de sesión que el orquestador ya posee y que
    /// `TurnoPersistido` exige; agruparlos en un struct intermedio solo
    /// trasladaría el problema al llamador.
    #[allow(clippy::too_many_arguments)]
    pub(crate) async fn persistir_turno(
        &self,
        estado: &EstadoTurno,
        user_id: Uuid,
        turno_id: Uuid,
        conversacion_id: Uuid,
        mensaje_usuario: &str,
        tokens_prompt_total: u32,
        tokens_complecion_total: u32,
        inicio: std::time::Instant,
    ) -> Result<()> {
        self.puertos
            .persistencia
            .guardar_turno(&TurnoPersistido {
                id: turno_id,
                conversacion_id,
                user_id,
                estado: "ok".into(),
                resumen: Some(mensajes_usuario_resumen(mensaje_usuario)),
                creado_en: chrono::Utc::now(),
                provider: Some(self.turno_config.provider.clone()),
                modelo: Some(self.turno_config.modelo.clone()),
                tokens_prompt: tokens_prompt_total,
                tokens_complecion: tokens_complecion_total,
                tools_ejecutadas: estado.tools_ejecutadas as u32,
                duracion_ms: inicio.elapsed().as_millis() as u64,
                error: None,
            })
            .await
    }

    /// Persiste la petición completa del usuario al inicio del turno. El
    /// `turnos.resumen` solo guarda 500 caracteres; para exportar la
    /// conversación exacta hace falta el texto íntegro en `mensajes`.
    /// Los llamadores que ya persisten el mensaje de usuario (servicio web)
    /// no deben llamar a este método para no duplicarlo.
    pub async fn persistir_mensaje_usuario(
        &self,
        conversacion_id: Uuid,
        contenido: &str,
    ) -> Result<()> {
        if conversacion_id == Uuid::nil() {
            return Ok(());
        }
        self.puertos
            .persistencia
            .guardar_mensaje(&MensajePersistido {
                id: Uuid::new_v4(),
                conversacion_id,
                rol: "user".into(),
                contenido: contenido.to_string(),
                creado_en: chrono::Utc::now(),
            })
            .await
    }

    /// [059A-S3] Persiste la respuesta del asistente y toca `actualizado_en` de
    /// la conversación (solo si hubo texto y la conversación es real; las
    /// tareas programadas pasan `conversacion_id = nil`).
    /// [129A-1] Los pensamientos del turno se persisten ANTES como filas
    /// `rol = "reasoning"`: el orden de inserción (+ `rowid` en el ORDER BY)
    /// los deja entre el mensaje del usuario y la respuesta al recargar, y el
    /// filtro de `historial_desde_persistencia` impide que viajen al proveedor.
    pub(crate) async fn persistir_respuesta_final(
        &self,
        estado: &EstadoTurno,
        conversacion_id: Uuid,
    ) -> Result<()> {
        if conversacion_id == Uuid::nil() {
            return Ok(());
        }
        let mut persistido = false;
        for razonamiento in estado
            .razonamientos
            .iter()
            .filter(|r| !r.trim().is_empty())
        {
            self.puertos
                .persistencia
                .guardar_mensaje(&MensajePersistido {
                    id: Uuid::new_v4(),
                    conversacion_id,
                    rol: "reasoning".into(),
                    contenido: razonamiento.clone(),
                    creado_en: chrono::Utc::now(),
                })
                .await?;
            persistido = true;
        }
        if let Some(respuesta) = &estado.respuesta_final {
            self.puertos
                .persistencia
                .guardar_mensaje(&MensajePersistido {
                    id: Uuid::new_v4(),
                    conversacion_id,
                    rol: "assistant".into(),
                    contenido: respuesta.clone(),
                    creado_en: chrono::Utc::now(),
                })
                .await?;
            persistido = true;
        }
        if persistido {
            self.puertos
                .persistencia
                .conversacion_tocar(conversacion_id)
                .await?;
        }
        Ok(())
    }

    /// [059A-S3] Telemetría del turno (no invasiva): emite el agregado con el
    /// motivo de cierre justo antes de `Done` y resetea el acumulador.
    pub(crate) async fn emitir_telemetria_y_done(
        &self,
        estado: &EstadoTurno,
        conversacion_id: Uuid,
        turno_id: Uuid,
        tx: &Sender<AgenteEvento>,
    ) {
        let compactaciones = {
            let contexto = self.contexto.lock().await;
            contexto.compactaciones()
        };
        let motivo = motivo_cierre(
            estado.respuesta_final.is_some(),
            estado.respuesta_final.is_none() && !tx.is_closed(),
            tx.is_closed(),
        );
        let evento = {
            /* [318A-15 F0] El guard de la telemetría no debe cruzar un await (el
             * runtime exige futures Send): se construye y resetea el acumulador
             * en un bloque propio y se envía fuera. */
            let mut acumulador = self.telemetria();
            let e = construir_evento(conversacion_id, motivo, compactaciones, &acumulador);
            *acumulador = TelemetriaTurno::nuevo();
            *self
                .sentinela_turno
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = crate::sentinela::SentinelaTurno::default();
            e
        };
        let _ = tx.send(evento).await;
        /* [V98] C2: propuesta de Plan Mode al cerrar el turno (la app la
         * revisa y la aplica, descarta o edita; el resumen trae los diffs). */
        if let Some(plan) = self.plan_actual().filter(crate::plan::tiene_cambios) {
            let _ = tx
                .send(AgenteEvento::PlanPropuesto {
                    cambios: crate::plan::cuenta_cambios(&plan),
                    resumen: crate::plan::resumen_plan(&plan),
                })
                .await;
        }
        let _ = tx.send(AgenteEvento::Done { turno_id }).await;
    }
}
