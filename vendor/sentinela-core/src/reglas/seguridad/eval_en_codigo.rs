/*! `eval-en-codigo`: texto que se convierte en código.

[por que] `eval` y `new Function` ejecutan una cadena como programa: si el texto viene de fuera
(petición, archivo, mensaje) es ejecución de código remoto, y si es propio, nadie puede revisarlo
ni tiparlo. La regla vieja lo cubría y el protocolo lo prohíbe; sin esta, `sentinela` dejaba pasar
lo que el gate anterior bloqueaba.

Se mira `codigo`: una cadena que habla de `eval(` —la propia regla, un mensaje de ayuda— no
ejecuta nada. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// [por que el contexto previo] `webview.eval("...")` de Tauri es un método que evalúa el motor del
/// navegador, no `eval` de JavaScript; `mi_eval(` es otra función. Solo cuenta la llamada suelta.
static EVAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?:^|[^.\w$])eval\s*\(|new\s+Function\s*\(")
});

pub struct EvalEnCodigo;

impl Regla for EvalEnCodigo {
    fn nombre(&self) -> &'static str { "eval-en-codigo" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`eval` o `new Function` con texto como código" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(eval) = EVAL.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && !apoyo::es_definicion_de_patron(l) && eval.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "texto ejecutado como código; usa una tabla de operaciones permitidas"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        EvalEnCodigo.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Ejecutar texto dispara; analizar texto (`JSON.parse`) y una cadena que lo menciona, no.
    #[test]
    fn el_eval_dispara_y_el_json_callan() {
        assert_eq!(cuenta("const r = eval('1 + 1');\n"), 1);
        assert_eq!(cuenta("const f = new Function('a', 'return a');\n"), 1);
        assert_eq!(cuenta("const d = JSON.parse(texto);\n"), 0);
        assert_eq!(cuenta("const ayuda = \"no uses eval( en producción\";\n"), 0);
        assert_eq!(cuenta("webview.eval(\"window.location.reload()\");\n"), 0);
        assert_eq!(cuenta("mi_eval(texto);\n"), 0);
    }
}
