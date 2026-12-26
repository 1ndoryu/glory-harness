/*! `promise-sin-catch`: un `.then(` que termina sin `.catch`.

[por que es un fallo de producción] Una promesa rechazada sin manejador no se ve: el usuario ve
una pantalla sin datos y el log no dice nada. No se marca si el `.then(` tiene un segundo
argumento (el manejador de rechazo) ni si la cadena acaba en `.catch`/`.finally`.

La comprobación es por sentencia: se sigue desde el `.then(` hasta que aparece `;` o una línea que
ya no forma parte de la cadena, y se exige un `.catch`/`.finally` dentro de ese tramo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static ENTONCES: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\.then\s*\("));
static MANEJA: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\.(catch|finally)\s*\("));

/// ¿El `.then(` de `linea` pasa un manejador de rechazo como segundo argumento?
///
/// Se cuenta la coma a nivel 0 del paréntesis de `then`: un `,` ahí es el segundo argumento.
fn segundo_argumento(linea: &str) -> bool {
    let Some(ini) = linea.find(".then") else { return false };
    let Some(abre) = linea.get(ini..).and_then(|t| t.find('(')).map(|p| ini + p) else { return false };
    let mut nivel = 0i32;
    for c in linea.get(abre..).unwrap_or("").chars() {
        match c {
            '(' | '[' | '{' => nivel += 1,
            ')' | ']' | '}' => {
                nivel -= 1;
                if nivel == 0 { return false; }
            }
            ',' if nivel == 1 => return true,
            _ => {}
        }
    }
    false
}

/// Paréntesis abiertos al final de la línea, contados desde el `.then(`.
fn profundidad_abierta(linea: &str) -> i32 {
    let desde = linea.find(".then").unwrap_or(0);
    linea.get(desde..).map(profundidad_de).unwrap_or(0)
}

fn profundidad_de(linea: &str) -> i32 {
    let mut d = 0i32;
    for c in linea.chars() {
        match c {
            '(' | '[' | '{' => d += 1,
            ')' | ']' | '}' => d -= 1,
            _ => {}
        }
    }
    d
}

/// ¿La cadena que empieza en `lineas[i]` tiene `.catch`/`.finally` antes de cerrarse?
///
/// El `})` cierra la cadena y el `.catch(` suele ir en la línea siguiente: sin esa mirada, toda
/// cadena multilínea con su `catch` al final salía como hallazgo.
fn cadena_cubierta(lineas: &[&str], i: usize, linea: &str, maneja: &Regex) -> bool {
    if maneja.is_match(linea) { return true; }
    let mut nivel = profundidad_abierta(linea);
    for (k, siguiente) in lineas.iter().skip(i + 1).take(200).enumerate() {
        if maneja.is_match(siguiente) { return true; }
        nivel += profundidad_de(siguiente);
        if nivel <= 0 {
            return lineas.get(i + 2 + k).is_some_and(|tras| maneja.is_match(tras));
        }
    }
    false
}

pub struct PromiseSinCatch;

impl Regla for PromiseSinCatch {
    fn nombre(&self) -> &'static str { "promise-sin-catch" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Cadena `.then()` sin `.catch` ni segundo argumento" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(entonces), Some(maneja)) = (ENTONCES.as_ref(), MANEJA.as_ref()) else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || !entonces.is_match(linea) || apoyo::es_definicion_de_patron(linea) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            // El segundo argumento (manejador de rechazo) puede estar en la línea siguiente.
            let hasta_arg = lineas.iter().skip(i).take(4).cloned().collect::<Vec<_>>().join("\n");
            if segundo_argumento(&hasta_arg) { continue; }
            // `return fetch(url).then(…)` entrega la promesa al que llama: el rechazo no se pierde
            // aquí, y reclamar un `catch` obligaría a tragarse el error en la función.
            // Igual una flecha con retorno implícito (`load: () => import(…).then(…)`).
            if linea.trim_start().starts_with("return ") { continue; }
            let antes_then = linea.split(".then").next().unwrap_or("");
            if antes_then.contains("=>") && !antes_then.trim_start().starts_with("void ") { continue; }
            // Un `await` en la misma sentencia propaga el rechazo al `try` del que llama; pedir un
            // `catch` dentro de la cadena sería tragarse el error y dejar de verlo arriba.
            let hasta_then = linea.split(".then").next().unwrap_or("");
            if hasta_then.contains("await") { continue; }
            // La cadena puede seguir en las líneas siguientes: se recorre hasta que el `then(`
            // cierra. Un `;` dentro del cuerpo (`{ …; }`) no termina la cadena: el `.catch` viene
            // después de la llave de cierre.
            if !cadena_cubierta(&lineas, i, linea, maneja) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "promesa sin manejador de rechazo; añade `.catch` o `await` con `try`"));
            }
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        PromiseSinCatch.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// El `.catch` que viene tras la llave de cierre cuenta, aunque el cuerpo lleve `;`.
    #[test]
    fn el_catch_despues_del_cuerpo_calla() {
        let con_catch = "import('x').then(({ a }) => {\n    a();\n}).catch(() => {});\n";
        assert_eq!(cuenta(con_catch), 0);
        let sin_catch = "import('x').then(({ a }) => {\n    a();\n});\n";
        assert_eq!(cuenta(sin_catch), 1);
        // Una promesa devuelta propaga el rechazo al que llama.
        assert_eq!(cuenta("return fetch(url).then((r) => r.blob());\n"), 0);
        // Una flecha que devuelve la promesa implícitamente también la entrega al que llama.
        assert_eq!(cuenta("const entry = { load: () => import('x').then((m) => m); };\n"), 0);
        assert_eq!(cuenta("void import('x').then((m) => m);\n"), 1);
        // El manejador de rechazo en la línea siguiente también cuenta.
        let dos_argumentos = "void copiar(t).then(\n  () => ok(),\n  () => fallo(),\n);\n";
        assert_eq!(cuenta(dos_argumentos), 0);
    }

    /// Una cadena con un cuerpo largo y el `.catch` al final también está cubierta.
    ///
    /// Caso real de `replica-sonido/interfaz/src/useMotor.ts`: el `.then` ocupa más de ocho
    /// líneas y el `.catch` quedaba fuera de la ventana.
    #[test]
    fn el_catch_al_final_de_un_cuerpo_largo_calla() {
        let cuerpo: String = (0..30).map(|k| format!("    linea{k}();\n")).collect();
        let cadena = format!(
            "pedir('/estado').then((e) => {{\n{cuerpo}}}).catch(() => fallo());\n"
        );
        assert_eq!(cuenta(&cadena), 0);
    }

    /// Cadena de varias líneas con el `.catch` en la línea siguiente al `})`: no es un hallazgo.
    ///
    /// Caso real de `workspace-manager/src-tauri/src/enlaces.js:92`, donde el `catch` vivía una
    /// línea después del cierre y la regla lo daba por ausente.
    #[test]
    fn el_catch_en_la_linea_siguiente_al_cierre_calla() {
        let cadena = concat!(
            "fetch('/api/x')\n",
            "  .then((r) => r.ok ? r.json() : null)\n",
            "  .then((estado) => {\n",
            "    apagada = estado === null;\n",
            "  })\n",
            "  .catch(() => conectar());\n",
        );
        assert_eq!(cuenta(cadena), 0);
    }

    /// `await import(...).then(...)`: el rechazo lo recoge el `try` de quien espera.
    #[test]
    fn un_then_esperado_con_await_no_es_hallazgo() {
        assert_eq!(cuenta("await import('fs').then((fs) => fs.writeFile('a', 'b'));\n"), 0);
        assert_eq!(cuenta("const f = import('fs').then((fs) => fs);\n"), 1, "sin await ni catch sigue siendo un fallo");
    }

    #[test]
    fn la_clase_de_una_libreria_no_es_huerfana() {
        assert!(crate::reglas::css::clase_huerfana::de_libreria("tiptap"));
        assert!(!crate::reglas::css::clase_huerfana::de_libreria("tiptapear"));
    }
}
