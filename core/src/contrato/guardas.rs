/* [04-09-2026] Guardas baratas de turno (Bloque 3, Fase 1): respuesta vacía y
 * repetición. Evidencia: hermes-agent `empty_response_guard.py` /
 * `repetition_guard.py`. Módulo PURO y determinista (sin I/O, sin SQL): el
 * runtime las aplica en la finalización del turno y los tests no necesitan
 * proveedor ni red.
 *
 * - Respuesta vacía → reintento único con aviso (el aviso se inyecta como
 *   mensaje de sistema antes de la llamada de reintento; quien decide el
 *   reintento es el runtime, aquí solo se define el texto).
 * - Repetición → detector por ventana: compara la respuesta nueva contra las
 *   últimas respuestas del asistente normalizadas; si supera el umbral, el
 *   runtime debe avisar (y opcionalmente abortar la respuesta repetida).
 * - Doom-loop → solo corta cuando la misma tool+args devuelve el mismo
 *   resultado varias veces seguidas; fallos distintos o polling con salida
 *   cambiante no se penalizan.
 * - Chanting → detecta una ventana de texto repetida en exceso durante el
 *   streaming (texto o razonamiento) y permite abortar la llamada.
 * - Cierre sin edición → si el modelo termina aplazando el trabajo o
 *   afirmando cambios sin haber editado y la petición pedía cambios, un
 *   reintento único con aviso (V44). */

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Configuración de guardas de un turno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardasTurno {
    /// Guardas activas. Falso desactiva todo (compatibilidad total).
    pub habilitadas: bool,
    /// Respuesta vacía → permitir un reintento con aviso.
    pub reintento_vacio: bool,
    /// [V44] Cierre sin edición: si el modelo termina aplazando el trabajo o
    /// afirmando cambios sin haber editado, permitir un reintento con aviso.
    pub reintento_sin_edicion: bool,
    /// [V56] Revisión final (opt-in `--revision`): tras editar y antes de
    /// cerrar, una pasada única con aviso para repasar el enunciado, los casos
    /// límite y las pruebas visibles. Apagada por defecto.
    pub revision_final: bool,
    /// Máximo de respuestas casi idénticas consecutivas toleradas (0 = off).
    pub umbral_repeticion: usize,
    /// Repeticiones consecutivas de la misma tool+args con el mismo resultado
    /// que disparan la guarda de doom-loop (0 = off). Al alcanzarlas avisa;
    /// si persiste, corta.
    pub doom_loop_repeticiones: usize,
}

impl Default for GuardasTurno {
    fn default() -> Self {
        Self {
            habilitadas: true,
            reintento_vacio: true,
            reintento_sin_edicion: true,
            revision_final: false,
            umbral_repeticion: 2,
            doom_loop_repeticiones: 4,
        }
    }
}

/// ¿El texto del asistente quedó vacío (solo blancos)?
#[must_use]
pub fn texto_vacio(texto: &str) -> bool {
    texto.trim().is_empty()
}

/// Normaliza un texto para comparar repeticiones: minúsculas y blancos
/// colapsados (ignora diferencias de formato/acento de mayúsculas, no de
/// contenido).
#[must_use]
pub fn normalizar(texto: &str) -> String {
    texto
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Cuenta cuántas de las últimas respuestas del asistente son casi idénticas
/// a la nueva (comparación normalizada). Solo mira la cola — una respuesta
/// antigua igual no cuenta como bucle activo.
#[must_use]
pub fn veces_repetida(nueva: &str, anteriores: &[String]) -> usize {
    let nueva = normalizar(nueva);
    if nueva.is_empty() {
        return 0;
    }
    anteriores
        .iter()
        .rev()
        .take_while(|anterior| normalizar(anterior) == nueva)
        .count()
}

/// Aviso de sistema inyectado antes del reintento tras una respuesta vacía.
#[must_use]
pub fn aviso_vacio() -> &'static str {
    "Tu respuesta anterior quedó vacía. Responde concretamente a la petición \
     del usuario: si no tienes certeza, dilo y propón el siguiente paso. No \
     repitas herramientas que ya ejecutaste."
}

/// ¿El runtime debe reintentar la llamada tras una respuesta vacía?
/// Decisión pura del runtime (la aplica en el bucle del turno): una sola
/// vez por turno, solo si las guardas están activas.
#[must_use]
pub fn decidir_reintento_vacio(guardas: &GuardasTurno, ya_reintentado: bool) -> bool {
    guardas.habilitadas && guardas.reintento_vacio && !ya_reintentado
}

/// Si la respuesta nueva repite ≥ umbral las últimas recientes, devuelve el
/// aviso que el runtime debe anexar a la respuesta (y emitir como Token).
/// `umbral == 0` desactiva la guarda por completo.
#[must_use]
pub fn aviso_por_repeticion(texto: &str, recientes: &[String], umbral: usize) -> Option<String> {
    if umbral == 0 {
        return None;
    }
    let n = veces_repetida(texto, recientes);
    (n >= umbral).then(|| aviso_repeticion(n))
}

/// Aviso cuando la respuesta repite casi verbatim respuestas anteriores.
#[must_use]
pub fn aviso_repeticion(n: usize) -> String {
    format!(
        "Estás repitiendo casi verbatim la respuesta anterior ({n} veces \
         seguidas). El usuario ya la vio. Reformula con contenido nuevo: \
         estado real, siguiente acción concreta o pregunta de decisión. Si no \
         hay nada nuevo que decir, cierra con el siguiente paso."
    )
}

/// Estado del detector de doom-loop de tools (misma tool+args con el mismo
/// resultado repetida). Vive en `EstadoTurno` y se actualiza tras cada tool.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoomLoopEstado {
    pub ultima_firma: Option<String>,
    pub ultimo_resultado: Option<u64>,
    pub repeticiones: usize,
    pub avisado_repeticion: bool,
}

/// Decisión del detector de doom-loop tras observar una tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccionDoomLoop {
    Continuar,
    Avisar(String),
    Cortar(String),
}

/// Firma estable de una llamada a tool para detectar repeticiones idénticas.
#[must_use]
pub fn firma_tool(nombre: &str, argumentos: &serde_json::Value) -> String {
    format!("{nombre}:{argumentos}")
}

/// Huella determinista del resultado de una tool (FNV-1a de 64 bits): evita
/// guardar salidas grandes en el estado y distingue polling con salida viva.
#[must_use]
pub fn huella_resultado(texto: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in texto.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Observa una tool ejecutada y decide si el turno debe continuar, avisar al
/// modelo para que cambie de estrategia o cortar el bucle. Solo cuenta como
/// repetición la misma firma con la misma huella de resultado: fallos de
/// tools/argumentos distintos y polling con salida cambiante nunca cortan.
/// Pura y determinista.
#[must_use]
pub fn observar_tool(
    estado: &mut DoomLoopEstado,
    firma: &str,
    resultado: &str,
    guardas: &GuardasTurno,
) -> AccionDoomLoop {
    if !guardas.habilitadas || guardas.doom_loop_repeticiones == 0 {
        return AccionDoomLoop::Continuar;
    }
    let huella = huella_resultado(resultado);
    let misma_llamada = estado.ultima_firma.as_deref() == Some(firma)
        && estado.ultimo_resultado == Some(huella);
    if misma_llamada {
        estado.repeticiones += 1;
    } else {
        estado.ultima_firma = Some(firma.to_string());
        estado.ultimo_resultado = Some(huella);
        estado.repeticiones = 1;
        estado.avisado_repeticion = false;
    }
    if estado.repeticiones < guardas.doom_loop_repeticiones {
        return AccionDoomLoop::Continuar;
    }
    let motivo = format!(
        "la tool se repitió {} veces seguidas con los mismos argumentos y el mismo resultado",
        estado.repeticiones
    );
    if estado.avisado_repeticion {
        AccionDoomLoop::Cortar(motivo)
    } else {
        estado.avisado_repeticion = true;
        AccionDoomLoop::Avisar(motivo)
    }
}

/// Resuelve las acciones observadas dentro de un mismo lote de tools: si el
/// lote ya incluye un aviso, no se corta en ese mismo turno (el modelo aún
/// debe ver el aviso); un corte solo procede si no hubo aviso previo en el
/// lote. Así el corte se evalúa por turno y no a mitad de un lote paralelo.
#[must_use]
pub fn resolver_lote(acciones: &[AccionDoomLoop]) -> AccionDoomLoop {
    let mut aviso: Option<String> = None;
    let mut corte: Option<String> = None;
    for accion in acciones {
        match accion {
            AccionDoomLoop::Continuar => {}
            AccionDoomLoop::Avisar(motivo) if aviso.is_none() => aviso = Some(motivo.clone()),
            AccionDoomLoop::Cortar(motivo) if aviso.is_none() && corte.is_none() => {
                corte = Some(motivo.clone());
            }
            _ => {}
        }
    }
    if let Some(motivo) = corte {
        AccionDoomLoop::Cortar(motivo)
    } else if let Some(motivo) = aviso {
        AccionDoomLoop::Avisar(motivo)
    } else {
        AccionDoomLoop::Continuar
    }
}

/// Aviso de sistema cuando el detector ve un posible bucle de tools.
#[must_use]
pub fn aviso_doom_loop(motivo: &str) -> String {
    format!(
        "Posible bucle de herramientas: {motivo}. Cambia de estrategia: no repitas \
         la misma llamada; revisa el resultado, prueba otra herramienta o explica \
         el bloqueo. Si vuelve a ocurrir, el turno se cortará."
    )
}

/// Aviso de sistema cuando el detector corta el turno por doom-loop.
#[must_use]
pub fn aviso_doom_loop_corte(motivo: &str) -> String {
    format!(
        "Turno cortado por bucle de herramientas: {motivo}. Cierra con un resumen \
         breve de lo hecho, lo pendiente y el siguiente paso."
    )
}

/// Mínimo de caracteres del buffer para evaluar chanting.
pub const CHANTING_MIN_CHARS: usize = 400;
/// Tamaño de la ventana repetida que se busca.
pub const CHANTING_VENTANA_CHARS: usize = 60;
/// Repeticiones de la ventana que disparan la guarda.
pub const CHANTING_REPETICIONES: usize = 5;
/// Tope del buffer conservado (solo interesan las repeticiones recientes).
pub const CHANTING_MAX_BUFFER: usize = 4000;

/// Detecta chanting: una ventana de `CHANTING_VENTANA_CHARS` caracteres
/// repetida al menos `CHANTING_REPETICIONES` veces y que cubre al menos la
/// mitad del texto. Devuelve el motivo si hay bucle degenerado.
#[must_use]
pub fn detectar_chanting(texto: &str) -> Option<String> {
    let chars: Vec<char> = texto.chars().collect();
    if chars.len() < CHANTING_MIN_CHARS {
        return None;
    }
    let mut indices: Vec<usize> = texto.char_indices().map(|(i, _)| i).collect();
    indices.push(texto.len());
    let mut conteos: HashMap<&str, usize> = HashMap::new();
    for i in 0..=chars.len() - CHANTING_VENTANA_CHARS {
        let ventana = &texto[indices[i]..indices[i + CHANTING_VENTANA_CHARS]];
        *conteos.entry(ventana).or_insert(0) += 1;
    }
    for &n in conteos.values() {
        if n >= CHANTING_REPETICIONES
            && n * CHANTING_VENTANA_CHARS * 2 >= chars.len()
        {
            return Some(format!(
                "ventana de {CHANTING_VENTANA_CHARS} caracteres repetida {n} veces"
            ));
        }
    }
    None
}

/// Guarda incremental de chanting para un stream: acumula fragmentos, evalúa
/// cada ~200 caracteres nuevos y avisa una sola vez. Conserva solo los
/// últimos `CHANTING_MAX_BUFFER` caracteres para que el coste no crezca.
#[derive(Debug, Default)]
pub struct GuardaChanting {
    buffer: String,
    desde_ultimo_chequeo: usize,
    avisado: bool,
}

impl GuardaChanting {
    #[must_use]
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Añade un fragmento del stream; devuelve el motivo la primera vez que
    /// detecta chanting.
    pub fn empujar(&mut self, fragmento: &str) -> Option<String> {
        self.buffer.push_str(fragmento);
        self.desde_ultimo_chequeo += fragmento.chars().count();
        let mut chars = self.buffer.chars().count();
        if chars > CHANTING_MAX_BUFFER {
            let sobra = chars - CHANTING_MAX_BUFFER;
            if let Some((byte_idx, _)) = self.buffer.char_indices().nth(sobra) {
                self.buffer.drain(..byte_idx);
            }
            chars = self.buffer.chars().count();
        }
        if self.avisado || chars < CHANTING_MIN_CHARS || self.desde_ultimo_chequeo < 200 {
            return None;
        }
        self.desde_ultimo_chequeo = 0;
        if let Some(motivo) = detectar_chanting(&self.buffer) {
            self.avisado = true;
            return Some(motivo);
        }
        None
    }

    #[must_use]
    pub fn texto(&self) -> &str {
        &self.buffer
    }
}

mod guardas_cierre;
pub use guardas_cierre::{
    aviso_edicion_no_aplicada, aviso_revision_final, aviso_sin_edicion,
    decidir_reintento_sin_edicion, decidir_revision_final, peticion_pide_edicion,
    texto_afirma_edicion, texto_aplaza_trabajo,
};

#[cfg(test)]
#[path = "guardas_pruebas.rs"]
mod tests;
