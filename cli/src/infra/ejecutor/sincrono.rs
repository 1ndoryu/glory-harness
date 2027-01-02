//! Rama síncrona del ejecutor (parte de `super`): corre con timeout y
//! devuelve la salida truncada a 8 KB. [V108] Una cadena `a && b` corre paso a
//! paso (cada paso ya validado por la jaula) y corta en el primer `rc != 0`.

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

use tokio::process::Command;
use tokio::sync::mpsc::UnboundedSender;

use glory_harness_core::error::Result;
use glory_harness_core::evento::FlujoConsola;
use glory_harness_core::ports::{ChunkConsola, ResultadoEjecucionComando};

use super::{EjecutorCliente, TIMEOUT_COMANDO};

/// [V108] Presupuesto total de una cadena `a && b`: no se arrancan más pasos
/// pasados estos segundos (el paso en curso conserva su timeout propio).
const PRESUPUESTO_CADENA: Duration = Duration::from_secs(300);

/// Resultado de un proceso hijo (paso suelto o miembro de una cadena).
struct PasoEjecutado {
    codigo_salida: Option<i32>,
    salida: String,
    truncada: bool,
}

impl EjecutorCliente {
    /// Corre UN paso ya construido: timeout, drenaje concurrente de los pipes
    /// y truncado a 8 KB. [209A-1 F1] Las lectoras son bombas por línea.
    async fn correr_paso(
        &self,
        mut cmd: Command,
        chunks: Option<UnboundedSender<ChunkConsola>>,
    ) -> Result<PasoEjecutado> {
        let mut child = cmd
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            // [209A-1 F4] Cancelación del turno a mitad de `wait()`: soltar
            // el `Child` mata al hijo en vez de dejarlo huérfano.
            .kill_on_drop(true)
            .spawn()?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        // [139A-8 F1] Drenaje CONCURRENTE de los pipes: si el hijo escribe
        // más que el buffer del pipe (~64 KB) y nadie lee, se bloquea y el
        // `wait()` muere por timeout aunque el comando sea instantáneo.
        let presupuesto = Arc::new(AtomicUsize::new(0));
        let drenar_out = tokio::spawn(Self::bombear(
            stdout,
            FlujoConsola::Stdout,
            chunks.clone(),
            Arc::clone(&presupuesto),
            None,
        ));
        let drenar_err = tokio::spawn(Self::bombear(
            stderr,
            FlujoConsola::Stderr,
            chunks,
            presupuesto,
            None,
        ));
        let estado = tokio::time::timeout(TIMEOUT_COMANDO, child.wait()).await;
        if estado.is_err() {
            // Timeout: matar PRIMERO para que los pipes lleguen a EOF.
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        let mut capturado = drenar_out.await.unwrap_or_default();
        capturado.extend_from_slice(&drenar_err.await.unwrap_or_default());
        match estado {
            Ok(Ok(status)) => {
                let (salida, truncada) = Self::truncar(&capturado);
                Ok(PasoEjecutado { codigo_salida: status.code(), salida, truncada })
            }
            Ok(Err(e)) => Err(e.into()),
            Err(_) => {
                let mut salida = format!(
                    "⏱ el comando excedió el límite de {} s y fue terminado\n",
                    TIMEOUT_COMANDO.as_secs()
                );
                salida.push_str(&String::from_utf8_lossy(&capturado));
                Ok(PasoEjecutado { codigo_salida: None, salida, truncada: true })
            }
        }
    }

    /// Rama síncrona: un comando suelto (salida y código tal cual) o una
    /// cadena `a && b` (un proceso por paso, cabecera con su código, corte en
    /// el primer fallo o al agotar el presupuesto; tope de 8 KB al conjunto).
    pub(super) async fn ejecutar_sincrono_en_vivo(
        &self,
        id: &str,
        comando: &str,
        chunks: Option<UnboundedSender<ChunkConsola>>,
    ) -> Result<ResultadoEjecucionComando> {
        let mut pasos = self.construir_comandos(comando)?;
        if pasos.len() == 1 {
            let (_, cmd) = pasos.remove(0);
            let p = self.correr_paso(cmd, chunks).await?;
            return Ok(ResultadoEjecucionComando {
                codigo_salida: p.codigo_salida,
                salida: p.salida,
                truncada: p.truncada,
                fondo: false,
                id_fondo: None,
                comando: comando.to_string(),
                id_ejecucion: id.to_string(),
            });
        }
        let total = pasos.len();
        let inicio = Instant::now();
        let mut texto = String::new();
        let mut truncada = false;
        let mut codigo_final: Option<i32> = Some(0);
        for (i, (paso, cmd)) in pasos.into_iter().enumerate() {
            if i > 0 && inicio.elapsed() >= PRESUPUESTO_CADENA {
                texto.push_str(&format!(
                    "\n[cadena detenida antes del paso {}/{total}: presupuesto de {} s agotado]",
                    i + 1,
                    PRESUPUESTO_CADENA.as_secs()
                ));
                codigo_final = None;
                break;
            }
            let p = self.correr_paso(cmd, chunks.clone()).await?;
            truncada |= p.truncada;
            codigo_final = p.codigo_salida;
            if i > 0 {
                texto.push('\n');
            }
            texto.push_str(&format!(
                "[paso {}/{total}] {paso} → código {}\n",
                i + 1,
                p.codigo_salida.map_or_else(|| "n/a".to_string(), |c| c.to_string())
            ));
            texto.push_str(&p.salida);
            if p.codigo_salida != Some(0) {
                texto.push_str(&format!("\n[cadena detenida en el paso {}/{total}]", i + 1));
                break;
            }
        }
        let (salida, truncada_cadena) = Self::truncar(texto.as_bytes());
        Ok(ResultadoEjecucionComando {
            codigo_salida: codigo_final,
            salida,
            truncada: truncada || truncada_cadena,
            fondo: false,
            id_fondo: None,
            comando: comando.to_string(),
            id_ejecucion: id.to_string(),
        })
    }
}

#[cfg(test)]
mod pruebas_cadena {
    use super::*;
    use glory_harness_core::ports::EjecutorComando;

    #[tokio::test]
    async fn cadena_corre_todos_los_pasos_y_suma_salidas() {
        let e = EjecutorCliente::nuevo();
        let r = e.ejecutar("echo uno && echo dos", false).await.unwrap();
        assert_eq!(r.codigo_salida, Some(0));
        assert!(r.salida.contains("[paso 1/2] echo uno"), "salida: {}", r.salida);
        assert!(r.salida.contains("[paso 2/2] echo dos"), "salida: {}", r.salida);
        assert!(r.salida.contains("uno") && r.salida.contains("dos"), "salida: {}", r.salida);
    }

    #[tokio::test]
    async fn cadena_corta_en_el_primer_fallo() {
        let e = EjecutorCliente::nuevo();
        let r = e
            .ejecutar(
                "echo uno && git rev-parse --verify refs/heads/no-existe-v108 && echo tres",
                false,
            )
            .await
            .unwrap();
        assert_ne!(r.codigo_salida, Some(0));
        assert!(r.salida.contains("uno"), "salida: {}", r.salida);
        assert!(!r.salida.contains("tres"), "salida: {}", r.salida);
        assert!(r.salida.contains("cadena detenida en el paso 2/3"), "salida: {}", r.salida);
    }

    #[tokio::test]
    async fn cadena_con_paso_denegado_no_ejecuta_nada() {
        let e = EjecutorCliente::nuevo();
        let r = e.ejecutar("echo uno && sh -c hola", false).await;
        assert!(r.is_err(), "debió denegar la cadena");
        let r = e.ejecutar("echo uno && echo dos", true).await;
        assert!(r.is_err(), "el fondo no admite cadenas");
    }
}
