//! Proxy LLM OpenAI-compatible con cadena de fallback, rotación de keys y
//! circuit breaker. Port agnóstico de `src/services/ai.rs` de task (plan
//! 318A-13, Fase 1b): **no** depende de `AiProviderKeys` ni de `AppError`;
//! usa tipos propios del núcleo ([`LlavesProveedor`], [`Error`]).
//!
//! El flujo: mensajes -> candidato solicitado (si el modelo es válido) ->
//! cadena de fallback -> rotación de keys del proveedor hasta una respuesta.

use crate::error::Error;
use serde::{Deserialize, Serialize};

mod modelo;
mod red;
mod stream;

pub use modelo::{
    candidatos_para, catalogo_proveedores, AiChatOptions, AiChatResult, AiMessage,
    AiNutritionResult, AiStreamResult, AiToolCall, LlavesProveedor,
};
/* [129A-2] El bundle de callbacks en vivo lo construye el runtime
 * (`tools.rs`), fuera de este módulo: se reexporta para él. */
pub use stream::SalidasVivo;

use modelo::{
    es_error_transitorio, mayuscula_primera, modelo_proveedor, resolver_candidatos,
    validar_mensajes, PROMPT_NUTRICION,
};

/// Estado del circuit breaker por proveedor (R7 del plan agente).
#[derive(Debug, Clone)]
struct CircuitoProveedor {
    fallos_consecutivos: u32,
    hasta: Option<std::time::Instant>,
}

/// Umbral de fallos consecutivos antes de abrir el circuito (cooldown 60s).
const CIRCUITO_UMBRAL: u32 = 3;
const CIRCUITO_COOLDOWN: std::time::Duration = std::time::Duration::from_secs(60);

/* [318A-10 02-09-2026] Reintentos con backoff para errores TRANSITORIOS.
 * Antes cada proveedor/key se probaba una sola vez: un 503 puntual de
 * commandcode (overload de Laguna) o un timeout de red abandonaba la vía sin
 * reintentar y saltaba a la siguiente, encadenando fallos hasta el error final.
 * Ahora los errores transitorios (503/429/5xx/timeout/red) se reintentan con
 * backoff exponencial; los permanentes (400/401/403/402/404) se descartan al
 * instante porque reintentar no los arregla (auth/billing/schema). */

/// Servicio LLM con las keys del entorno. `Clone` es barato (reqwest::Client
/// comparte el pool internamente), así que vive directo en el estado del
/// consumidor. El circuit breaker (fallos consecutivos por proveedor) vive en
/// un `Mutex` compartido: `Clone` no duplica el estado.
#[derive(Debug, Clone)]
pub struct LlmProviderService {
    llaves: LlavesProveedor,
    client: reqwest::Client,
    circuito:
        std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, CircuitoProveedor>>>,
}

/// Parámetros agrupados de un request de streaming (evita la firma larga;
/// [318A-13] clippy too_many_arguments).
#[derive(Clone, Copy)]
struct SolicitudStream<'a> {
    proveedor: &'a str,
    api_key: &'a str,
    modelo: &'a str,
    mensajes: &'a [AiMessage],
    opciones: &'a AiChatOptions,
    tools: &'a [serde_json::Value],
}

impl LlmProviderService {
    pub fn new(llaves: LlavesProveedor) -> Self {
        /* Timeout de 45s por llamada al proveedor (paridad con wp_remote_post
         * del PHP); el TimeoutLayer global da el margen de la petición.
         *
         * [059A-S7] Excepción justificada de expect-produccion-rs: la firma
         * `new -> Self` está fijada por consumidores externos (PROYECTO TASKS
         * handlers/mod.rs llama `LlmProviderService::new` sin Result) y
         * `Client::builder().build()` solo falla por backend TLS/proxy mal
         * configurado a nivel máquina — infalible en runtime normal. Si algún
         * día el builder admite un fallo real, migrar `new` a `-> Result`. */
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(45))
            .build()
            // sentinela-ok(panico-en-produccion-rs): Client::builder().build() solo falla por backend TLS/proxy mal configurado a nivel máquina; la firma `new -> Self` está fijada por consumidores externos.
            .expect("reqwest client builder is infallible");
        Self {
            llaves,
            client,
            circuito: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
        }
    }

    /// ¿Está el proveedor en cooldown por fallos consecutivos?
    fn proveedor_abierto(&self, proveedor: &str) -> bool {
        let estado = self
            .circuito
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match estado.get(proveedor) {
            Some(c) => c
                .hasta
                .map(|hasta| std::time::Instant::now() < hasta)
                .unwrap_or(false),
            None => false,
        }
    }

    /// Registra un fallo (abre el circuito tras N consecutivos) o un acierto
    /// (cierra el circuito y resetea el contador).
    fn registrar_fallo(&self, proveedor: &str) {
        let mut estado = self
            .circuito
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entrada = estado
            .entry(proveedor.to_string())
            .or_insert(CircuitoProveedor {
                fallos_consecutivos: 0,
                hasta: None,
            });
        entrada.fallos_consecutivos += 1;
        if entrada.fallos_consecutivos >= CIRCUITO_UMBRAL {
            entrada.hasta = Some(std::time::Instant::now() + CIRCUITO_COOLDOWN);
            tracing::warn!(
                proveedor,
                fallos = entrada.fallos_consecutivos,
                cooldown_s = 60,
                "circuit breaker abierto"
            );
        }
    }

    fn registrar_acierto(&self, proveedor: &str) {
        let mut estado = self
            .circuito
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entrada) = estado.get_mut(proveedor) {
            entrada.fallos_consecutivos = 0;
            entrada.hasta = None;
        }
    }

    /* [318A-10 02-09-2026] Fallo PERMANENTE (400/401/403/402/404): NO abre el
     * circuito ni cuenta para el cooldown. Reintentar no arregla auth/billing/
     * schema, y contarlos solo provocaba que proveedores con 403 (groq) o 402
     * (cerebras) entraran en cooldown injustificadamente y bloquearan la vía
     * durante 60s aunque el problema fuera de la cuenta, no del servicio. */
    fn registrar_fallo_permanente(&self, proveedor: &str) {
        tracing::debug!(
            proveedor,
            "fallo permanente del proveedor (no abre circuito)"
        );
    }

    pub async fn enviar_chat(
        &self,
        mensajes: Vec<AiMessage>,
        provider: &str,
        modelo: &str,
        opciones: AiChatOptions,
    ) -> Result<AiChatResult, Error> {
        let mensajes_validos = validar_mensajes(mensajes)?;
        let mut errores: Vec<String> = Vec::new();

        for (proveedor, modelo) in resolver_candidatos(provider, modelo) {
            /* [29-08-2026] Circuit breaker (R7): si el proveedor lleva N fallos
             * consecutivos, se aparta 60s y se prueba el siguiente de la cadena. */
            if self.proveedor_abierto(proveedor) {
                errores.push(format!(
                    "{proveedor}/{modelo}: proveedor en cooldown por fallos consecutivos"
                ));
                continue;
            }
            let keys = self.keys_para(proveedor);
            let intento = if keys.is_empty() {
                self.intentar_sin_key(proveedor, modelo, &mensajes_validos, &opciones, &mut errores)
                    .await
            } else {
                self.intentar_con_keys(
                    proveedor,
                    modelo,
                    keys,
                    &mensajes_validos,
                    &opciones,
                    &mut errores,
                )
                .await
            };
            if let Some(resultado) = intento {
                return Ok(resultado);
            }
        }

        /* [26-08-2026] Reportar TODA la cadena de errores (sin duplicados por
         * proveedor/modelo), no solo el último: ocultar los fallos previos
         * impedía diagnosticar por qué cerebras/groq no respondían. */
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

    /// Intento sin key: solo `glory` (gloryapi local puede no exigirla). El
    /// resto de proveedores anota el aviso y sigue con el siguiente candidato.
    async fn intentar_sin_key(
        &self,
        proveedor: &str,
        modelo: &str,
        mensajes: &[AiMessage],
        opciones: &AiChatOptions,
        errores: &mut Vec<String>,
    ) -> Option<AiChatResult> {
        if proveedor != "glory" {
            errores.push(format!(
                "No hay API key configurada para {proveedor} en el entorno"
            ));
            return None;
        }
        match self
            .ejecutar_request_con_reintentos(proveedor, "", modelo, mensajes, opciones)
            .await
        {
            Ok(resultado) => {
                self.registrar_acierto(proveedor);
                Some(resultado)
            }
            Err(error) => {
                tracing::warn!(%error, proveedor, modelo, "glory sin key falló");
                self.anotar_fallo(proveedor, modelo, &error, errores);
                None
            }
        }
    }

    /// Prueba cada key del proveedor con reintentos; devuelve el primer éxito
    /// o `None` (anotando cada fallo en el circuit breaker y en `errores`).
    async fn intentar_con_keys(
        &self,
        proveedor: &str,
        modelo: &str,
        keys: &[String],
        mensajes: &[AiMessage],
        opciones: &AiChatOptions,
        errores: &mut Vec<String>,
    ) -> Option<AiChatResult> {
        for key in keys {
            if let Some(resultado) = self
                .intentar_key(proveedor, modelo, key, mensajes, opciones, errores)
                .await
            {
                return Some(resultado);
            }
        }
        None
    }

    /// Un intento con una key: éxito (con acierto registrado) o fallo anotado.
    async fn intentar_key(
        &self,
        proveedor: &str,
        modelo: &str,
        key: &str,
        mensajes: &[AiMessage],
        opciones: &AiChatOptions,
        errores: &mut Vec<String>,
    ) -> Option<AiChatResult> {
        match self
            .ejecutar_request_con_reintentos(proveedor, key, modelo, mensajes, opciones)
            .await
        {
            Ok(resultado) => {
                self.registrar_acierto(proveedor);
                Some(resultado)
            }
            Err(error) => {
                self.anotar_fallo(proveedor, modelo, &error, errores);
                None
            }
        }
    }

    /// Registra el fallo en el circuit breaker (transitorio o permanente) y
    /// lo suma a la lista de errores de la cadena.
    fn anotar_fallo(&self, proveedor: &str, modelo: &str, error: &Error, errores: &mut Vec<String>) {
        if es_error_transitorio(error) {
            self.registrar_fallo(proveedor);
        } else {
            self.registrar_fallo_permanente(proveedor);
        }
        errores.push(format!("{proveedor}/{modelo}: {error}"));
    }


    pub async fn estimar_nutricion(
        &self,
        descripcion: String,
        provider: &str,
        modelo: &str,
    ) -> Result<AiNutritionResult, Error> {
        let descripcion = descripcion.trim().to_string();
        if descripcion.is_empty() || descripcion.chars().count() > 1200 {
            return Err(Error::Validacion("Descripción de comida inválida".into()));
        }

        let mensajes = vec![
            AiMessage::texto("system", PROMPT_NUTRICION),
            AiMessage::texto("user", descripcion.clone()),
        ];
        let respuesta = self
            .enviar_chat(
                mensajes,
                provider,
                modelo,
                AiChatOptions {
                    temperature: 0.1,
                    /* [26-08-2026] 180 era el contrato PHP, pero los modelos
                     * actuales (compound-mini, gpt-oss, qwen) razonan antes de
                     * responder: con presupuesto corto se cortan en thinking y
                     * devuelven content vacío o JSON truncado. 512 deja margen. */
                    max_tokens: 512,
                    reasoning_effort: None,
                    /* [20-09-2026] Estimación puntual: sin sesión estable (el
                     * transporte genera un UUID por llamada). */
                    sesion_externa: None,
                },
            )
            .await?;

        /* El modelo puede devolver el JSON envuelto en backticks de markdown
         * y/o precedido de un bloque think.../think (modelos que razonan en
         * voz alta). Se limpia todo eso antes de parsear. */
        let contenido = respuesta.contenido.trim();
        /* [26-08-2026] Los modelos que razonan en voz alta (compound-mini,
         * qwen, gpt-oss) pueden envolver su razonamiento en think.../think
         * ANTES del JSON. Hay que remover el bloque COMPLETO (etiquetas y
         * contenido interior), no solo las etiquetas: si el texto del
         * razonamiento queda pegado al JSON, el parseo falla. */
        let sin_think = quitar_bloques_think(contenido);
        let sin_think = sin_think.trim();
        let json = sin_think
            .strip_prefix("```json")
            .or_else(|| sin_think.strip_prefix("```"))
            .map(str::trim_start)
            .unwrap_or(sin_think)
            .trim_end_matches("```")
            .trim();

        let datos: serde_json::Value = serde_json::from_str(json).map_err(|_| {
            Error::Proveedor {
                detalle: format!(
                    "La IA no devolvió macros válidos. Reintenta con una descripción más concreta (JSON: {})",
                    contenido.chars().take(120).collect::<String>()
                ),
                causa: None,
            }
        })?;

        let numero = |clave: &str| -> Option<i64> {
            datos
                .get(clave)
                .and_then(serde_json::Value::as_f64)
                .map(|v| v.round() as i64)
        };
        let calorias = numero("calorias").ok_or_else(|| Error::Proveedor {
            detalle: "La IA no devolvió macros válidos. Reintenta con una descripción más concreta"
                .into(),
            causa: None,
        })?;

        Ok(AiNutritionResult {
            calorias,
            proteinas: numero("proteinas").unwrap_or(0),
            carbohidratos: numero("carbohidratos").unwrap_or(0),
            grasas: numero("grasas").unwrap_or(0),
            azucar: numero("azucar").unwrap_or(0),
            descripcion: mayuscula_primera(&descripcion),
            provider: respuesta.provider,
            modelo: respuesta.modelo,
        })
    }
}

impl LlmProviderService {
    fn keys_para(&self, proveedor: &str) -> &[String] {
        match proveedor {
            "cerebras" => &self.llaves.cerebras,
            "groq" => &self.llaves.groq,
            "deepseek" => &self.llaves.deepseek,
            "glory" => &self.llaves.glory,
            "commandcode" => &self.llaves.commandcode,
            "opencode-go" => &self.llaves.opencode_go,
            "sybil" => &self.llaves.sybil,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod pruebas;

/// Quita los bloques `...` completos (etiquetas y contenido) que algunos
/// modelos que razonan en voz alta ponen antes del JSON.
fn quitar_bloques_think(texto: &str) -> String {
    let mut sin_think = texto.to_string();
    loop {
        let inicio = sin_think.find("<think");
        let fin = sin_think.find("</think");
        match (inicio, fin) {
            (Some(i), Some(f)) if f > i => {
                let antes = &sin_think[..i];
                let despues = &sin_think[f + "</think".len()..];
                sin_think = format!("{antes}{despues}");
            }
            _ => break,
        }
    }
    sin_think
}
