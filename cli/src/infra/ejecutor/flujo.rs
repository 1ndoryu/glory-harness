//! Flujo de salida del ejecutor (parte de `super`): construcción sin shell,
//! bomba de pipes por línea, anillo y truncado a 8 KB.
//!
//! Sin cambio de comportamiento: los bloques `impl` vivían en `ejecutor.rs`
//! (partición 309A-3; el archivo superaba el límite + god-object).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;

use glory_harness_core::aplicar_entorno_minimo;
use glory_harness_core::error::{Error, Result};
use glory_harness_core::evento::FlujoConsola;
use glory_harness_core::ports::ChunkConsola;

use super::super::jaula::construir_pasos;
use super::{
    ConsolaViva, EjecutorCliente, LIMITE_LINEA_STREAM, LIMITE_RING_BYTES, LIMITE_SALIDA,
    LIMITE_STREAM_BYTES,
};

impl EjecutorCliente {
    /// [V108] Un `Command` por paso de la cadena `a && b`: cada paso ya pasó
    /// la jaula (`construir_pasos`, mismas reglas que un comando suelto).
    /// La denegación se traduce a `Error::Sandbox` con el mensaje de la jaula.
    /// [139A-8 F3n/K2] Punto único de spawn del modelo: el hijo NO hereda el
    /// entorno del operador (claves LLM) — solo el subconjunto mínimo
    /// (`aplicar_entorno_minimo`).
    pub(super) fn construir_comandos(&self, comando: &str) -> Result<Vec<(String, Command)>> {
        let mut pasos = construir_pasos(comando, self.raiz.as_ref())
            .map_err(|motivo| Error::Sandbox(format!("jaula: {motivo}")))?;
        for (_, cmd) in &mut pasos {
            aplicar_entorno_minimo(cmd);
        }
        Ok(pasos)
    }

    /// Un solo comando (fondo y atajos): una cadena `&&` se rechaza aquí
    /// (el fondo lanza un único proceso hijo; la cadena va en primer plano).
    pub(super) fn construir_comando(&self, comando: &str) -> Result<Command> {
        let mut pasos = self.construir_comandos(comando)?;
        if pasos.len() != 1 {
            return Err(Error::Sandbox(
                "jaula: las secuencias `&&` solo van en primer plano (fondo=false)".to_string(),
            ));
        }
        Ok(pasos.remove(0).1)
    }

    /// [209A-1 F1] Bomba de un pipe: reenvía cada línea a `chunks` (hasta el
    /// tope compartido `presupuesto`) y devuelve los bytes CRUDOS para el
    /// resultado final. Conversión `lossy` como `truncar` (la salida OEM de
    /// Windows no es UTF-8 y `read_line` la cortaría en seco). Si el receptor
    /// se fue (turno cerrado) solo acumula. `None` = modo sin streaming.
    /// [209A-1 F2] `anillo`: la viva a cuyo ring se empuja cada línea
    /// (recortada igual que el stream); `None` en la rama síncrona (su
    /// resultado final ya es el transcript).
    pub(super) async fn bombear<T>(
        tubo: Option<T>,
        flujo: FlujoConsola,
        chunks: Option<tokio::sync::mpsc::UnboundedSender<ChunkConsola>>,
        presupuesto: Arc<AtomicUsize>,
        anillo: Option<Arc<ConsolaViva>>,
    ) -> Vec<u8>
    where
        T: AsyncRead + Unpin + Send + 'static,
    {
        let Some(tubo) = tubo else {
            return Vec::new();
        };
        let mut lector = BufReader::new(tubo);
        let mut crudo = Vec::new();
        let mut segmento = Vec::new();
        loop {
            segmento.clear();
            let leido = lector.read_until(b'\n', &mut segmento).await;
            if !matches!(leido, Ok(n) if n > 0) {
                break;
            }
            crudo.extend_from_slice(&segmento);
            let texto = String::from_utf8_lossy(&segmento);
            let cruda = texto.trim_end_matches(['\r', '\n']);
            let mut linea: String = cruda.chars().take(LIMITE_LINEA_STREAM).collect();
            if linea.len() < cruda.len() {
                linea.push_str("…(línea recortada)");
            }
            Self::reenviar_si_cabe(&chunks, &anillo, &presupuesto, flujo, &linea);
            if let Some(v) = &anillo {
                Self::empujar_anillo(v, flujo, &linea).await;
            }
        }
        crudo
    }

    /// [V69] Reenvía una línea al turno si el canal sigue abierto y queda presupuesto de stream.
    /// [219A-4] Sin `chunks` (consola propia: ningún turno la emite) no hay a quién enviar, pero
    /// el anillo se empuja aparte: `salida` y la UI lo leen de ahí. Extraído de `bombear` para
    /// bajar la anidación.
    fn reenviar_si_cabe(
        chunks: &Option<tokio::sync::mpsc::UnboundedSender<ChunkConsola>>,
        anillo: &Option<Arc<ConsolaViva>>,
        presupuesto: &AtomicUsize,
        flujo: FlujoConsola,
        linea: &str,
    ) {
        let Some(tx) = chunks else { return };
        // Turno cerrado o consola desacoplada: no se envía, pero
        // la viva sigue visible en `comando_lista` vía su anillo.
        let suelta = anillo
            .as_ref()
            .is_some_and(|v| v.suelta.load(Ordering::Relaxed));
        if tx.is_closed() || suelta {
            return;
        }
        let reservado = presupuesto.fetch_add(linea.len(), Ordering::Relaxed);
        if reservado < LIMITE_STREAM_BYTES {
            let _ = tx.send(ChunkConsola { flujo, linea: linea.to_string() });
        }
    }

    /// [209A-1 F2] Empuja una línea al anillo, descartando las más antiguas
    /// al superar `LIMITE_RING_BYTES` (contador para el fin).
    pub(super) async fn empujar_anillo(viva: &Arc<ConsolaViva>, flujo: FlujoConsola, linea: &str) {
        let mut anillo = viva.anillo.lock().await;
        let mut bytes = viva.bytes_anillo.load(Ordering::Relaxed);
        bytes += linea.len();
        anillo.push_back(ChunkConsola {
            flujo,
            linea: linea.to_string(),
        });
        while bytes > LIMITE_RING_BYTES {
            if let Some(vieja) = anillo.pop_front() {
                bytes = bytes.saturating_sub(vieja.linea.len());
                viva.bytes_descartados
                    .fetch_add(vieja.linea.len(), Ordering::Relaxed);
            } else {
                break;
            }
        }
        viva.bytes_anillo.store(bytes, Ordering::Relaxed);
    }

    /// [139A-8 F1] Truncado a 8 KB en BYTES (no en chars): la salida OEM
    /// (`dir`, `ping`…) llega con tildes/ñ que `from_utf8_lossy` convierte
    /// en `�` (3 bytes); contar chars dejaba pasar hasta 3× el límite y
    /// rompía el contrato de 8 KB. El corte respeta borde de char.
    /// [V69] Cabeza + cola + errores reales: el final (donde fallan tests y
    /// compiladores) ya no se pierde en el primer corte.
    pub(super) fn truncar(salida: &[u8]) -> (String, bool) {
        let texto = String::from_utf8_lossy(salida);
        glory_harness_core::salida::comprimir_salida(&texto, LIMITE_SALIDA)
    }
}
