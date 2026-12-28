//! [V44] Cierre del turno: respuesta final con guardas (vacío, repetición y
//! cierre sin edición). Extraído de `turno/mod.rs` para dejar sitio a la
//! guarda nueva sin pasar de 450 líneas efectivas.

use tokio::sync::mpsc::Sender;

use serde_json::Value;

use crate::error::Result;
use crate::evento::AgenteEvento;
use crate::guardas::{
    aviso_por_repeticion, aviso_vacio, decidir_reintento_sin_edicion, decidir_reintento_vacio,
    decidir_revision_final, texto_vacio,
};
use crate::llm::AiMessage;
use crate::nucleo::runtime::AgentRuntime;

use super::{EstadoTurno, PasoIteracion};

impl AgentRuntime {
    /// [059A-S3] El modelo respondió sin tool_calls: guardas de turno en la
    /// finalización. Una respuesta repetida casi verbatim lleva aviso anexado
    /// (el usuario ve que el modelo sabe que se repite); una respuesta vacía
    /// permite UN reintento con aviso de sistema (sin re-ejecutar tools).
    /// [V44] Un cierre que aplaza el trabajo o afirma cambios sin haber
    /// editado (con una petición que pedía cambios) permite UN reintento con
    /// aviso. Todas desactivables vía `set_guardas`.
    pub(super) async fn gestionar_respuesta_final(
        &self,
        estado: &mut EstadoTurno,
        mut ultimo_contenido: String,
        enviados_vivo: usize,
        tokens_prompt_total: u32,
        tokens_complecion_total: u32,
        tx: &Sender<AgenteEvento>,
    ) -> Result<PasoIteracion> {
        let guardas = { *self.guardas.lock().unwrap_or_else(|p| p.into_inner()) };
        if texto_vacio(&ultimo_contenido)
            && decidir_reintento_vacio(&guardas, estado.ya_reintentado)
        {
            estado.ya_reintentado = true;
            estado
                .mensajes
                .push(AiMessage::texto("system", aviso_vacio()));
            return Ok(PasoIteracion::ReintentarVacio);
        }
        let modo = self.modo_efectivo();
        let permite_edicion = modo != "plan" && modo != "meta";
        let peticion = ultima_peticion_usuario(&estado.mensajes);
        if let Some(aviso) = decidir_reintento_sin_edicion(
            &guardas,
            estado.ya_reintentado_sin_edicion,
            !estado.archivos_tocados.is_empty() || estado.edicion_bloqueada,
            permite_edicion,
            &ultimo_contenido,
            &peticion,
        ) {
            estado.ya_reintentado_sin_edicion = true;
            self.telemetria().registrar_reintento_sin_edicion();
            if !ultimo_contenido.trim().is_empty() {
                estado
                    .mensajes
                    .push(AiMessage::texto("assistant", ultimo_contenido.clone()));
            }
            estado.mensajes.push(AiMessage::texto("system", aviso));
            return Ok(PasoIteracion::ReintentarSinEdicion);
        }
        if let Some(aviso) = decidir_revision_final(
            &guardas,
            estado.ya_revisado,
            !estado.archivos_tocados.is_empty(),
            permite_edicion,
            &ultimo_contenido,
            &peticion,
        ) {
            estado.ya_revisado = true;
            self.telemetria().registrar_reintento_revision();
            if !ultimo_contenido.trim().is_empty() {
                estado
                    .mensajes
                    .push(AiMessage::texto("assistant", ultimo_contenido.clone()));
            }
            estado.mensajes.push(AiMessage::texto("system", aviso));
            return Ok(PasoIteracion::ReintentarRevision);
        }
        if !texto_vacio(&ultimo_contenido) {
            if let Some(aviso) = aviso_por_repeticion(
                &ultimo_contenido,
                &estado.respuestas_asistente,
                guardas.umbral_repeticion,
            ) {
                ultimo_contenido.push('\n');
                ultimo_contenido.push_str(&aviso);
            }
        }
        /* [129A-2] Sin duplicados: si el texto ya fluyó en vivo, solo viaja la
         * cola pendiente (`enviados_vivo..`, con el aviso ya anexado si lo
         * hubo); si nada salió en vivo (respuesta corta o vía no-stream), el
         * `Token` completo de siempre. Corte seguro a borde de delta: los
         * fragmentos en vivo son concatenación exacta de deltas `&str`. */
        let cola = ultimo_contenido.get(enviados_vivo.min(ultimo_contenido.len())..).unwrap_or("");
        if !cola.is_empty() {
            let _ = tx
                .send(AgenteEvento::Token {
                    texto: cola.to_string(),
                })
                .await;
        }
        let _ = tx
            .send(AgenteEvento::Usage {
                tokens_prompt: tokens_prompt_total,
                tokens_complecion: tokens_complecion_total,
                ocupacion_pct: None,
                provider: None,
                modelo: None,
            })
            .await;
        if !ultimo_contenido.trim().is_empty() {
            estado.respuesta_final = Some(ultimo_contenido.clone());
            estado.respuestas_asistente.push(ultimo_contenido);
        }
        Ok(PasoIteracion::FinalizarTurno)
    }
}

/// [V44] Texto de la última petición del usuario en el turno (el mensaje
/// puede llevar `[ENTORNO]` anexado; los verbos de edición siguen presentes).
fn ultima_peticion_usuario(mensajes: &[AiMessage]) -> String {
    mensajes
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .and_then(|m| match &m.content {
            Value::String(t) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::llm::{LlavesProveedor, LlmProviderService};
    use crate::nucleo::memoria::soporte::TiendaPrueba;
    use crate::nucleo::runtime::{PuertosHarness, TurnoConfig};
    use crate::tool::AgentToolRegistry;
    use std::sync::Arc;
    use tokio::sync::mpsc;
    use uuid::Uuid;

    fn runtime_de_prueba(modo: &str) -> AgentRuntime {
        AgentRuntime::nuevo(
            AgentToolRegistry::new(),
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
            TurnoConfig {
                modo: modo.into(),
                ..TurnoConfig::default()
            },
        )
    }

    fn estado_con(peticion: &str) -> EstadoTurno {
        EstadoTurno::nuevo("sistema".into(), vec![], peticion.into(), Uuid::nil())
    }

    #[tokio::test]
    async fn cierre_que_aplaza_sin_editar_reintenta_una_vez() {
        let runtime = runtime_de_prueba("predeterminado");
        let mut estado = estado_con("Añade --ref a jcode_bench.py");
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let texto = "PENDIENTE: aplicar los cambios. Si quieres, lo hago en el próximo turno.";
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::ReintentarSinEdicion));
        assert!(estado.ya_reintentado_sin_edicion);
        assert_eq!(
            runtime.telemetria().reintentos_sin_edicion,
            1,
            "la telemetría del turno cuenta el reintento de la guarda (V53)"
        );
        assert!(
            estado.respuesta_final.is_none(),
            "no cierra el turno con el aplazo"
        );
        assert!(matches!(
            estado.mensajes.last().map(|m| m.role.as_str()),
            Some("system")
        ));
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(
            matches!(paso, PasoIteracion::FinalizarTurno),
            "solo un reintento por turno"
        );
    }

    #[tokio::test]
    async fn cierre_con_edicion_hecha_no_reintenta() {
        let runtime = runtime_de_prueba("predeterminado");
        let mut estado = estado_con("Añade --ref a jcode_bench.py");
        estado
            .archivos_tocados
            .insert("scripts/bench/jcode_bench.py".into(), "contenido".into());
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let texto = "He aplicado los cambios y los tests pasan.";
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::FinalizarTurno));
        assert!(estado.respuesta_final.is_some());
    }

    #[tokio::test]
    async fn cierre_con_edicion_bloqueada_por_aprobacion_no_reintenta() {
        /* [V53] `file_patch` pidió aprobación y no se ejecutó: el modelo cierra
         * preguntando «¿Confirmas los cambios?» y la guarda no debe reintentar
         * (pedir confirmación es lo correcto cuando la política bloquea). */
        let runtime = runtime_de_prueba("predeterminado");
        let mut estado = estado_con("Añade --ref a jcode_bench.py");
        estado.edicion_bloqueada = true;
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let texto = "Voy a modificar jcode_bench.py. ¿Confirmas los cambios?";
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::FinalizarTurno));
        assert_eq!(runtime.telemetria().reintentos_sin_edicion, 0);
    }

    #[tokio::test]
    async fn cierre_en_modo_plan_no_reintenta() {
        let runtime = runtime_de_prueba("plan");
        let mut estado = estado_con("Añade --ref a jcode_bench.py");
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let texto = "Si quieres, lo hago en el próximo turno.";
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::FinalizarTurno));
    }
    fn runtime_con_revision() -> AgentRuntime {
        let runtime = runtime_de_prueba("predeterminado");
        let mut guardas = runtime.guardas();
        guardas.revision_final = true;
        runtime.set_guardas(guardas);
        runtime
    }

    #[tokio::test]
    async fn revision_final_reintenta_una_vez_tras_editar() {
        let runtime = runtime_con_revision();
        let mut estado = estado_con("Implementa el parser según docs/formato.md");
        estado
            .archivos_tocados
            .insert("importador/csv_parser.py".into(), "contenido".into());
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let texto = "Listo: implementé el parser y los tests visibles pasan.";
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::ReintentarRevision));
        assert!(estado.ya_revisado);
        assert_eq!(runtime.telemetria().reintentos_revision, 1);
        assert!(estado.respuesta_final.is_none(), "no cierra antes de revisar");
        assert!(matches!(
            estado.mensajes.last().map(|m| m.role.as_str()),
            Some("system")
        ));
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, texto.into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(
            matches!(paso, PasoIteracion::FinalizarTurno),
            "solo una pasada de revisión por turno"
        );
        assert_eq!(runtime.telemetria().reintentos_revision, 1);
    }

    #[tokio::test]
    async fn revision_final_apagada_por_defecto_no_reintenta() {
        let runtime = runtime_de_prueba("predeterminado");
        let mut estado = estado_con("Implementa el parser según docs/formato.md");
        estado
            .archivos_tocados
            .insert("importador/csv_parser.py".into(), "contenido".into());
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, "Listo.".into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::FinalizarTurno));
        assert_eq!(runtime.telemetria().reintentos_revision, 0);
    }

    #[tokio::test]
    async fn revision_final_sin_edicion_no_reintenta() {
        let runtime = runtime_con_revision();
        let mut estado = estado_con("Implementa el parser según docs/formato.md");
        let (tx, _rx) = mpsc::channel::<AgenteEvento>(16);
        let paso = runtime
            .gestionar_respuesta_final(&mut estado, "Listo.".into(), 0, 0, 0, &tx)
            .await
            .expect("paso");
        assert!(matches!(paso, PasoIteracion::FinalizarTurno));
        assert_eq!(runtime.telemetria().reintentos_revision, 0);
    }

}
