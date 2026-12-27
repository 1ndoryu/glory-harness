//! [059A-N S2] Split mecánico de `llm.rs`: red/HTTP: reintentos con backoff, streaming, hojear_stream y parseo de tool_calls. Movimiento puro — sin
//! cambios de lógica; el contenido se cortó por rangos del archivo original.
//!
use super::modelo::{
    es_dialecto_responses, es_error_transitorio, parsear_tool_calls, url_solicitud,
};
use super::*;

const REINTENTOS_TRANSITORIOS: u32 = 2;
const BACKOFF_BASE_MS: u64 = 500;

/// Espera de backoff exponencial entre reintentos (0.5s, 1.5s). Devuelve
/// inmediatamente si el intento es el primero (sin espera previa).
async fn esperar_backoff(intento: u32) {
    if intento == 0 {
        return;
    }
    let ms = BACKOFF_BASE_MS * 2u64.pow(intento);
    tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
}

mod cuerpos;
mod respuestas;

pub(crate) use cuerpos::construir_cuerpo_responses;
#[cfg(test)]
pub(crate) use cuerpos::construir_cuerpo_stream;

/// Datos fijos de un intento de stream (la key varía por intento).
#[derive(Clone, Copy)]
struct ContextoStream<'a> {
    proveedor: &'a str,
    modelo: &'a str,
    mensajes: &'a [AiMessage],
    opciones: &'a AiChatOptions,
    tools: &'a [serde_json::Value],
}

impl LlmProviderService {
    /// Registra el fallo de un intento de stream en el circuit breaker y en la
    /// lista de errores que se devuelve al agotar la cadena.
    fn anotar_fallo_stream(
        &self,
        proveedor: &str,
        modelo: &str,
        error: &Error,
        errores: &mut Vec<String>,
    ) {
        if es_error_transitorio(error) {
            self.registrar_fallo(proveedor);
        } else {
            self.registrar_fallo_permanente(proveedor);
        }
        tracing::warn!(%error, proveedor, modelo, "stream del proveedor falló");
        errores.push(format!("{proveedor}/{modelo}: {error}"));
    }

    /// Prueba un candidato (proveedor/modelo) con sus keys en streaming.
    /// `Ok(Some)` = éxito; `Ok(None)` = fallos anotados en `errores`; `Err` =
    /// cancelación del cliente que debe abortar la cadena.
    async fn intentar_candidato_stream(
        &self,
        ctx: ContextoStream<'_>,
        salidas: &mut SalidasVivo<'_>,
        errores: &mut Vec<String>,
    ) -> Result<Option<AiStreamResult>, Error> {
        /* [29-08-2026] Circuit breaker (R7): mismo criterio que enviar_chat. */
        if self.proveedor_abierto(ctx.proveedor) {
            errores.push(format!(
                "{}/{}: proveedor en cooldown por fallos consecutivos",
                ctx.proveedor, ctx.modelo
            ));
            return Ok(None);
        }
        let keys = self.keys_para(ctx.proveedor);
        if keys.is_empty() {
            errores.push(format!(
                "No hay API key configurada para {} en el entorno",
                ctx.proveedor
            ));
            return Ok(None);
        }
        for key in keys {
            let solicitud = SolicitudStream {
                proveedor: ctx.proveedor,
                api_key: key.as_str(),
                modelo: ctx.modelo,
                mensajes: ctx.mensajes,
                opciones: ctx.opciones,
                tools: ctx.tools,
            };
            match self
                .ejecutar_request_stream_con_reintentos(solicitud, salidas)
                .await
            {
                Ok(resultado) => return Ok(Some(self.acierto(ctx.proveedor, resultado))),
                /* Cancelación del cliente: no es fallo del proveedor y no
                 * hay que probar el siguiente — abortar el stream. */
                Err(Error::Cancelado) => return Err(Error::Cancelado),
                Err(error) => self.anotar_fallo_stream(ctx.proveedor, ctx.modelo, &error, errores),
            }
        }
        Ok(None)
    }

    /// Cierra el circuito del proveedor y devuelve el resultado del stream.
    fn acierto(&self, proveedor: &str, resultado: AiStreamResult) -> AiStreamResult {
        self.registrar_acierto(proveedor);
        resultado
    }

    /// [29-08-2026] Streaming SSE hacia el proveedor (agente, plan Fase 0/1).
    /// Emite cada token vía `on_token` (para el contrato SSE del agente) y
    /// acumula tool_calls en streaming. `tools` es la lista de schemas OpenAI
    /// (vacía = llamada sin tools). Fallback: si el proveedor no soporta
    /// streaming (o falla al abrir el stream), se hace una llamada no-stream y
    /// se emite un único `on_token` con la respuesta completa.
    pub async fn enviar_chat_stream(
        &self,
        mensajes: Vec<AiMessage>,
        provider: &str,
        modelo: &str,
        opciones: AiChatOptions,
        tools: Vec<serde_json::Value>,
        mut salidas: SalidasVivo<'_>,
    ) -> Result<AiStreamResult, Error> {
        let mensajes_validos = validar_mensajes(mensajes)?;
        let mut errores: Vec<String> = Vec::new();

        for (proveedor, modelo) in resolver_candidatos(provider, modelo) {
            let ctx = ContextoStream {
                proveedor,
                modelo,
                mensajes: &mensajes_validos,
                opciones: &opciones,
                tools: &tools,
            };
            match self
                .intentar_candidato_stream(ctx, &mut salidas, &mut errores)
                .await
            {
                Ok(Some(resultado)) => return Ok(resultado),
                Ok(None) => {}
                Err(error) => return Err(error),
            }
        }

        let mut unicos: Vec<String> = Vec::new();
        for e in &errores {
            if !unicos.contains(e) {
                unicos.push(e.clone());
            }
        }
        let detalle = if unicos.is_empty() {
            "sin errores de proveedor".to_string()
        } else {
            unicos.join(" | ")
        };
        Err(Error::Proveedor {
            detalle: format!("No se pudo contactar un modelo IA disponible: {detalle}"),
            causa: None,
        })
    }

    /// Request con stream=true; parsea líneas SSE `data: {...}` acumulando
    /// content y tool_calls. Fallback interno a no-stream si el proveedor
    /// responde sin SSE (algunos proxies devuelven JSON directo).
    async fn ejecutar_request_stream(
        &self,
        solicitud: SolicitudStream<'_>,
        salidas: SalidasVivo<'_>,
    ) -> Result<AiStreamResult, Error> {
        let SolicitudStream {
            proveedor,
            api_key,
            modelo,
            mensajes,
            opciones,
            tools,
        } = solicitud;
        let url = url_solicitud(proveedor, modelo);
        /* [20-09-2026] Dialecto Responses (muse-spark en OpenCode Go): otro
         * endpoint, otro cuerpo y otro parseo SSE. El resto del flujo
         * (reintentos, fallback, cancelación) no cambia. */
        let dialecto_responses = es_dialecto_responses(proveedor, modelo);
        let body = if dialecto_responses {
            /* Reexportado arriba: lo usan este stream y los tests de `super`. */
            construir_cuerpo_responses(modelo, mensajes, opciones, tools, true)
        } else {
            cuerpos::construir_cuerpo_stream(proveedor, modelo, mensajes, opciones, tools)
        };
        let respuesta = respuestas::enviar_solicitud(
            self.cliente(),
            proveedor,
            modelo,
            api_key,
            &url,
            &body,
            opciones.sesion_externa.as_deref(),
        )
        .await?;

        /* Fallback no-stream: si el proveedor no devuelve text/event-stream
         * (p. ej. un proxy que responde JSON directo), se hace la llamada
         * normal y se emite un único token. */
        if !respuestas::respuesta_es_stream(&respuesta) {
            return respuestas::resultado_no_stream(respuesta, proveedor, modelo, salidas.token).await;
        }

        let (
            contenido,
            razonamiento,
            tool_calls,
            tokens_prompt,
            tokens_complecion,
            tokens_cache,
            finish_reason,
            modelo_real,
        ) = if dialecto_responses {
            super::stream::hojear_responses_stream(respuesta, salidas).await?
        } else {
            super::stream::hojear_stream(respuesta, salidas).await?
        };
        let tool_calls = parsear_tool_calls(tool_calls);

        /* Prioridad: modelo_real del SSE > modelo solicitado. */
        let modelo_final = if modelo_real.is_empty() {
            modelo.to_string()
        } else {
            modelo_real
        };

        Ok(AiStreamResult {
            contenido,
            razonamiento,
            tool_calls,
            tokens_prompt,
            tokens_complecion,
            tokens_cache,
            finish_reason,
            provider: proveedor.to_string(),
            modelo: modelo_final,
        })
    }

    /* [318A-10 02-09-2026] Envoltorio con reintentos: solo reintenta errores
     * transitorios (503/429/5xx/timeout/red) con backoff exponencial. Los
     * errores permanentes (4xx de auth/billing/schema) fallan al primer
     * intento para no añadir latencia inútil. */
    pub(crate) async fn ejecutar_request_con_reintentos(
        &self,
        proveedor: &str,
        api_key: &str,
        modelo: &str,
        mensajes: &[AiMessage],
        opciones: &AiChatOptions,
    ) -> Result<AiChatResult, Error> {
        let mut ultimo_error: Option<Error> = None;
        for intento in 0..=REINTENTOS_TRANSITORIOS {
            let resultado = self
                .ejecutar_request(proveedor, api_key, modelo, mensajes, opciones)
                .await;
            let error = match resultado {
                Ok(resultado) => return Ok(resultado),
                Err(error) => error,
            };
            if !es_error_transitorio(&error) || intento >= REINTENTOS_TRANSITORIOS {
                return Err(error);
            }
            tracing::warn!(
                %error,
                proveedor,
                modelo,
                intento,
                "error transitorio del proveedor, reintentando"
            );
            ultimo_error = Some(error);
            esperar_backoff(intento).await;
        }
        Err(ultimo_error.unwrap_or_else(|| Error::Proveedor {
            detalle: "Error transitorio sin detalle".into(),
            causa: None,
        }))
    }

    /// Igual que `ejecutar_request_con_reintentos` pero para streaming (agente).
    /// La cancelación del cliente (Error::Cancelado) se propaga sin reintento.
    async fn ejecutar_request_stream_con_reintentos(
        &self,
        solicitud: SolicitudStream<'_>,
        salidas: &mut SalidasVivo<'_>,
    ) -> Result<AiStreamResult, Error> {
        let SolicitudStream {
            proveedor, modelo, ..
        } = solicitud;
        let mut ultimo_error: Option<Error> = None;
        for intento in 0..=REINTENTOS_TRANSITORIOS {
            /* Por intento se re-prestan los callbacks (el bundle se mueve por
             * valor a cada intento; sin re-préstamo no compilaría el retry). */
            let por_intento = SalidasVivo {
                token: &mut *salidas.token,
                razonamiento: &mut *salidas.razonamiento,
            };
            let resultado = self.ejecutar_request_stream(solicitud, por_intento).await;
            let error = match resultado {
                Ok(resultado) => return Ok(resultado),
                Err(Error::Cancelado) => return Err(Error::Cancelado),
                Err(error) => error,
            };
            if !es_error_transitorio(&error) || intento >= REINTENTOS_TRANSITORIOS {
                return Err(error);
            }
            tracing::warn!(
                %error,
                proveedor,
                modelo,
                intento,
                "error transitorio del proveedor, reintentando"
            );
            ultimo_error = Some(error);
            esperar_backoff(intento).await;
        }
        Err(ultimo_error.unwrap_or_else(|| Error::Proveedor {
            detalle: "Error transitorio sin detalle".into(),
            causa: None,
        }))
    }
}

impl LlmProviderService {
    async fn ejecutar_request(
        &self,
        proveedor: &str,
        api_key: &str,
        modelo: &str,
        mensajes: &[AiMessage],
        opciones: &AiChatOptions,
    ) -> Result<AiChatResult, Error> {
        let url = url_solicitud(proveedor, modelo);
        /* [20-09-2026] Dialecto Responses (muse-spark): sin temperature ni
         * messages; `reasoning.effort+summary` en vez de `reasoning_effort`. */
        let dialecto_responses = es_dialecto_responses(proveedor, modelo);

        /* Cuerpo en `cuerpos::armar_body_request` (309A-3). */
        let body =
            cuerpos::armar_body_request(proveedor, modelo, mensajes, opciones, dialecto_responses);

        /* Envío + validación de status en `respuestas::post_json` (309A-3). */
        let datos = respuestas::post_json(
            self.cliente(),
            proveedor,
            &url,
            api_key,
            dialecto_responses,
            opciones.sesion_externa.as_deref(),
            &body,
        )
        .await?;

        /* Texto en `respuestas::extraer_contenido` (309A-3). */
        let contenido = respuestas::extraer_contenido(&datos, dialecto_responses)?;

        /* Resultado común en `respuestas::armar_resultado_chat` (309A-3). */
        Ok(respuestas::armar_resultado_chat(
            proveedor,
            modelo,
            dialecto_responses,
            contenido,
            &datos,
        ))
    }
}
