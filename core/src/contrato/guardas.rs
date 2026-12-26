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
 *   runtime debe avisar (y opcionalmente abortar la respuesta repetida). */

use serde::{Deserialize, Serialize};

/// Configuración de guardas de un turno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuardasTurno {
    /// Guardas activas. Falso desactiva todo (compatibilidad total).
    pub habilitadas: bool,
    /// Respuesta vacía → permitir un reintento con aviso.
    pub reintento_vacio: bool,
    /// Máximo de respuestas casi idénticas consecutivas toleradas (0 = off).
    pub umbral_repeticion: usize,
    /// Repeticiones consecutivas de la misma tool+args que disparan la guarda
    /// de doom-loop (0 = off). Al alcanzarlas avisa; si persiste, corta.
    pub doom_loop_repeticiones: usize,
    /// Fallos consecutivos de tools sin progreso que disparan la guarda de
    /// doom-loop (0 = off). Al alcanzarlos avisa; si persiste, corta.
    pub doom_loop_fallos: usize,
}

impl Default for GuardasTurno {
    fn default() -> Self {
        Self {
            habilitadas: true,
            reintento_vacio: true,
            umbral_repeticion: 2,
            doom_loop_repeticiones: 3,
            doom_loop_fallos: 3,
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

/// Estado del detector de doom-loop de tools (misma tool+args repetida o
/// fallos consecutivos sin progreso). Vive en `EstadoTurno` y se actualiza
/// tras cada tool.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DoomLoopEstado {
    pub ultima_firma: Option<String>,
    pub repeticiones: usize,
    pub fallos_consecutivos: usize,
    pub avisado_repeticion: bool,
    pub avisado_fallos: bool,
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

/// Observa una tool ejecutada y decide si el turno debe continuar, avisar al
/// modelo para que cambie de estrategia o cortar el bucle. Pura y determinista.
#[must_use]
pub fn observar_tool(
    estado: &mut DoomLoopEstado,
    firma: &str,
    ok: bool,
    guardas: &GuardasTurno,
) -> AccionDoomLoop {
    if !guardas.habilitadas
        || (guardas.doom_loop_repeticiones == 0 && guardas.doom_loop_fallos == 0)
    {
        return AccionDoomLoop::Continuar;
    }
    if estado.ultima_firma.as_deref() == Some(firma) {
        estado.repeticiones += 1;
    } else {
        estado.ultima_firma = Some(firma.to_string());
        estado.repeticiones = 1;
        estado.avisado_repeticion = false;
    }
    if ok {
        estado.fallos_consecutivos = 0;
        estado.avisado_fallos = false;
    } else {
        estado.fallos_consecutivos += 1;
    }
    let repite = guardas.doom_loop_repeticiones > 0
        && estado.repeticiones >= guardas.doom_loop_repeticiones;
    let falla = guardas.doom_loop_fallos > 0
        && estado.fallos_consecutivos >= guardas.doom_loop_fallos;
    if !repite && !falla {
        return AccionDoomLoop::Continuar;
    }
    let motivo = if repite {
        format!(
            "la tool se repitió {} veces seguidas con los mismos argumentos",
            estado.repeticiones
        )
    } else {
        format!(
            "{} fallos consecutivos de tools sin progreso",
            estado.fallos_consecutivos
        )
    };
    let avisado = if repite {
        estado.avisado_repeticion
    } else {
        estado.avisado_fallos
    };
    if avisado {
        AccionDoomLoop::Cortar(motivo)
    } else {
        if repite {
            estado.avisado_repeticion = true;
        } else {
            estado.avisado_fallos = true;
        }
        AccionDoomLoop::Avisar(motivo)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vacio_por_blancos() {
        assert!(texto_vacio(""));
        assert!(texto_vacio("   \n\t "));
        assert!(!texto_vacio("ok"));
    }

    #[test]
    fn normalizacion_colapsa_y_minusculiza() {
        assert_eq!(normalizar("  Hola   MUNDO\n"), "hola mundo");
        assert_eq!(normalizar("Hola mundo"), normalizar("  hola  MUNDO "));
    }

    #[test]
    fn repeticion_cuenta_solo_la_cola() {
        let viejas = vec![
            "respuesta vieja".to_string(),
            "igual que nueva".to_string(),
            "igual que nueva".to_string(),
        ];
        // Dos seguidas al final → 2 (la vieja intermedia corta el take_while
        // porque recorre desde el final hacia atrás: ["igual","igual","vieja"]).
        assert_eq!(veces_repetida("igual que nueva", &viejas), 2);
    }

    #[test]
    fn repeticion_ignora_distintas_y_vacias() {
        let viejas = vec!["una cosa".to_string(), "otra cosa".to_string()];
        assert_eq!(veces_repetida("tercera cosa", &viejas), 0);
        assert_eq!(veces_repetida("   ", &viejas), 0);
        assert_eq!(veces_repetida("", &[]), 0);
    }

    #[test]
    fn repeticion_una_sola() {
        let viejas = vec!["mismo texto".to_string()];
        assert_eq!(veces_repetida("Mismo texto", &viejas), 1);
    }

    #[test]
    fn default_activo_con_umbral_2() {
        let g = GuardasTurno::default();
        assert!(g.habilitadas && g.reintento_vacio);
        assert_eq!(g.umbral_repeticion, 2);
    }

    #[test]
    fn reintento_vacio_una_sola_vez_y_respeta_config() {
        let g = GuardasTurno::default();
        assert!(decidir_reintento_vacio(&g, false));
        assert!(
            !decidir_reintento_vacio(&g, true),
            "solo un reintento por turno"
        );
        let desactivado = GuardasTurno {
            habilitadas: false,
            ..GuardasTurno::default()
        };
        assert!(!decidir_reintento_vacio(&desactivado, false));
        let sin_reintento = GuardasTurno {
            reintento_vacio: false,
            ..GuardasTurno::default()
        };
        assert!(!decidir_reintento_vacio(&sin_reintento, false));
    }

    #[test]
    fn aviso_por_repeticion_solo_al_superar_umbral() {
        let recientes = vec!["mismo texto".to_string(), "mismo texto".to_string()];
        assert!(aviso_por_repeticion("Mismo texto", &recientes, 2).is_some());
        assert!(
            aviso_por_repeticion("Mismo texto", &recientes, 3).is_none(),
            "3 repetidas seguidas necesarias para umbral 3"
        );
        assert!(
            aviso_por_repeticion("Mismo texto", &recientes, 0).is_none(),
            "umbral 0 = guarda apagada"
        );
        assert!(
            aviso_por_repeticion("texto distinto", &recientes, 2).is_none(),
            "respuesta nueva sin repetición no avisa"
        );
    }

    #[test]
    fn doom_loop_avisa_y_corta_repeticion_identica() {
        let g = GuardasTurno::default();
        let mut e = DoomLoopEstado::default();
        let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
        assert_eq!(observar_tool(&mut e, &f, true, &g), AccionDoomLoop::Continuar);
        assert_eq!(observar_tool(&mut e, &f, true, &g), AccionDoomLoop::Continuar);
        assert!(matches!(
            observar_tool(&mut e, &f, true, &g),
            AccionDoomLoop::Avisar(_)
        ));
        assert!(matches!(
            observar_tool(&mut e, &f, true, &g),
            AccionDoomLoop::Cortar(_)
        ));
    }

    #[test]
    fn doom_loop_avisa_y_corta_fallos_consecutivos() {
        let g = GuardasTurno::default();
        let mut e = DoomLoopEstado::default();
        let f1 = firma_tool("comando", &serde_json::json!({"cmd": "a"}));
        let f2 = firma_tool("comando", &serde_json::json!({"cmd": "b"}));
        assert_eq!(observar_tool(&mut e, &f1, false, &g), AccionDoomLoop::Continuar);
        assert_eq!(observar_tool(&mut e, &f2, false, &g), AccionDoomLoop::Continuar);
        assert!(matches!(
            observar_tool(&mut e, &f1, false, &g),
            AccionDoomLoop::Avisar(_)
        ));
        assert!(matches!(
            observar_tool(&mut e, &f2, false, &g),
            AccionDoomLoop::Cortar(_)
        ));
    }

    #[test]
    fn doom_loop_se_resetea_con_progreso() {
        let g = GuardasTurno::default();
        let mut e = DoomLoopEstado::default();
        let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
        assert_eq!(observar_tool(&mut e, &f, true, &g), AccionDoomLoop::Continuar);
        assert_eq!(observar_tool(&mut e, &f, true, &g), AccionDoomLoop::Continuar);
        assert!(matches!(
            observar_tool(&mut e, &f, true, &g),
            AccionDoomLoop::Avisar(_)
        ));
        let otra = firma_tool("file_read", &serde_json::json!({"ruta": "b"}));
        assert_eq!(observar_tool(&mut e, &otra, true, &g), AccionDoomLoop::Continuar);
        assert_eq!(e.repeticiones, 1);
        assert!(!e.avisado_repeticion && !e.avisado_fallos);
    }
}
