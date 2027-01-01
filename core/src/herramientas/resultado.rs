//! [139A-8 F4/S1] Resultado de ejecutar una tool (extraído de `tool.rs` sin
//! cambios de semántica): texto legible para el LLM + estado.

/// [V97] Tope de la salida visible de una tool en el evento `ToolResult` y
/// en la tabla `acciones` (tarjeta de la app). Lo que exceda se recorta
/// conservando cabeza y cola: el front muestra lo esencial sin inflar SSE/BD.
pub const SALIDA_MAX: usize = 4_000;

/// [V97] Salida recortada para la tarjeta de tool (`None` si está vacía).
/// Con más de `SALIDA_MAX` chars conserva la mitad inicial y la final.
#[must_use]
pub fn recortar_salida(contenido: &str) -> Option<String> {
    let texto = contenido.trim_end();
    if texto.trim().is_empty() {
        return None;
    }
    let total = texto.chars().count();
    if total <= SALIDA_MAX {
        return Some(texto.to_string());
    }
    let mitad = SALIDA_MAX / 2;
    let cabeza: String = texto.chars().take(mitad).collect();
    let cola: String = texto.chars().skip(total - mitad).collect();
    Some(format!("{cabeza}\n… ({total} chars, recortado) …\n{cola}"))
}

/// Resultado de ejecutar una tool: texto legible para el LLM + estado.
#[derive(Debug, Clone)]
pub struct AgentToolResult {
    pub ok: bool,
    pub contenido: String,
    /// Resumen corto para auditoría (sin secretos, sin contenido largo).
    pub resumen: String,
    /// [31-08-2026] Fase 4: diff de líneas del cambio (file_write/file_patch)
    /// para mostrarlo en el front; `None` si no aplica.
    pub diff: Option<String>,
    /// [069A-1 F6] Evento extra que el runtime emite junto a `ToolResult`
    /// (p. ej. `AgenteEvento::ToolNavegador` con captura base64). El front
    /// lo consume para mostrar la imagen.
    pub evento_extra: Option<crate::evento::AgenteEvento>,
    /// [209A-1 F1] Id de ejecución de consola (tool `comando`): el runtime
    /// lo copia al evento `ToolResult` para que la UI paree el resultado con
    /// los eventos `consola_*`. `None` en el resto de tools.
    pub consola_id: Option<String>,
}

impl AgentToolResult {
    #[must_use]
    pub fn ok(contenido: impl Into<String>, resumen: impl Into<String>) -> Self {
        Self {
            ok: true,
            contenido: contenido.into(),
            resumen: resumen.into(),
            diff: None,
            evento_extra: None,
            consola_id: None,
        }
    }

    /// Resultado ok con diff de líneas (para tools que modifican archivos).
    #[must_use]
    pub fn ok_con_diff(
        contenido: impl Into<String>,
        resumen: impl Into<String>,
        diff: Option<String>,
    ) -> Self {
        Self {
            ok: true,
            contenido: contenido.into(),
            resumen: resumen.into(),
            diff,
            evento_extra: None,
            consola_id: None,
        }
    }

    #[must_use]
    pub fn error(contenido: impl Into<String>) -> Self {
        Self {
            ok: false,
            contenido: contenido.into(),
            resumen: "error".to_string(),
            diff: None,
            evento_extra: None,
            consola_id: None,
        }
    }

    /// Constructor con evento_extra (p. ej. captura base64 del navegador).
    #[must_use]
    pub fn ok_con_evento(
        contenido: impl Into<String>,
        resumen: impl Into<String>,
        evento_extra: crate::evento::AgenteEvento,
    ) -> Self {
        Self {
            ok: true,
            contenido: contenido.into(),
            resumen: resumen.into(),
            diff: None,
            evento_extra: Some(evento_extra),
            consola_id: None,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn salida_vacia_o_blanca_no_se_expone() {
        assert!(recortar_salida("").is_none());
        assert!(recortar_salida("  \n\t ").is_none());
    }

    #[test]
    fn salida_corta_se_conserva_sin_marca() {
        let texto = "ok: 12 tests\n";
        assert_eq!(recortar_salida(texto).as_deref(), Some("ok: 12 tests"));
    }

    #[test]
    fn salida_larga_conserva_cabeza_y_cola() {
        let mut texto = String::from("INICIO ");
        texto.push_str(&"x".repeat(SALIDA_MAX * 2));
        texto.push_str(" FINAL");
        let recortada = recortar_salida(&texto).expect("recortada");
        assert!(recortada.starts_with("INICIO "), "conserva la cabeza");
        assert!(recortada.ends_with(" FINAL"), "conserva la cola");
        assert!(recortada.contains("recortado"), "marca el corte");
        assert!(recortada.chars().count() < texto.chars().count());
    }

    #[test]
    fn salida_multibyte_no_parte_chars() {
        let texto = "ñ".repeat(SALIDA_MAX + 10);
        let recortada = recortar_salida(&texto).expect("recortada");
        assert!(recortada.starts_with('ñ') && recortada.contains("recortado"));
    }
}
