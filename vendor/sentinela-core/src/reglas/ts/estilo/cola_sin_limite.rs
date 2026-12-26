/*! `cola-sin-limite`: un búfer que solo crece.

[por que] Una cola en memoria (eventos, mensajes, resultados) sin tope es una fuga lenta: crece
hasta que el proceso muere, y el fallo aparece lejos de la causa. Se marca cuando un `push`/`unshift`
sobre una colección declarada en el mismo archivo no tiene ninguna comprobación de tamaño cerca.

Se pide ver la declaración en el archivo para no acusar a un array ajeno: sin declaración no se
conoce el nombre y la regla calla. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Declaración de una colección mutable: `const cola: X[] = []`, `let buffer = []`.
static DECLARA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?m)\b(const|let|var)\s+([A-Za-z_$][\w$]*)\s*(:[^=\n]+)?=\s*\[\s*\]")
});
/// Tope cerca del `push`: `.length >= N`, `.length > N`, `.length === N`, `>= MAX`.
static TOPE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(length|size)\s*(>=|>|===|==)\s*[\w.]+")
});

pub struct ColaSinLimite;

impl Regla for ColaSinLimite {
    fn nombre(&self) -> &'static str { "cola-sin-limite" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Colección que crece sin tope" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(declara), Some(tope)) = (DECLARA.as_ref(), TOPE.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for c in declara.captures_iter(&vista.codigo) {
            let Some(nombre) = c.get(2).map(|m| m.as_str()) else { continue };
            let Some(inicio) = c.get(0) else { continue };
            let linea_decl = vista.linea_de(inicio.start());
            // [por que solo las de fuera de una función] Un array local que se llena y se devuelve
            // (`positions` de una geometría) no es una fuga: muere con la llamada. La regla busca
            // búferes que sobreviven: los del módulo.
            if e.funciones.iter().any(|f| en_rango(linea_decl, f.linea, f.lineas)) { continue; }
            // Un método de clase (`  scan() { const r = [] … }`) no lo detecta `firma`, pero su
            // sangría lo delata: una declaración con sangría vive dentro de algo.
            if lineas[linea_decl.saturating_sub(1)].starts_with([' ', '\t']) { continue; }
            // Solo colecciones que el archivo realmente empuja.
            let empuja = format!(r"\b{nombre}\s*\.\s*(push|unshift)\s*\(");
            let Ok(empuja) = Regex::new(&empuja) else { continue };
            for (i, linea) in lineas.iter().enumerate() {
                let ln = i + 1;
                if ln == linea_decl || e.en_test(ln) || !empuja.is_match(linea) { continue; }
                if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
                // Ventana: la declaración y las 12 líneas alrededor del push. El tope suele estar
                // justo después (`push` y luego `if (length > max) shift()`), no antes.
                let desde = linea_decl.saturating_sub(1).min(i.saturating_sub(12));
                let hasta = (i + 12).min(lineas.len().saturating_sub(1));
                if apoyo::alguna(&lineas, desde, hasta, tope) { continue; }
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    format!("`{nombre}` crece sin tope; descarta o rechaza al llegar al máximo")));
            }
        }
        salida
    }
}

/// La línea cae dentro del cuerpo de la función (declaración + sus líneas).
fn en_rango(linea: usize, inicio: usize, largas: u32) -> bool {
    let fin = inicio.saturating_add(largas as usize);
    (inicio..=fin).contains(&linea)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn corre(texto: &str) -> Vec<Hallazgo> {
        ColaSinLimite.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned()))
    }

    /// Un temporal que se llena y se devuelve no es una fuga; el búfer del módulo sí.
    #[test]
    fn el_temporal_local_calla_y_el_buffer_del_modulo_dispara() {
        let local = "export function geometria(n: number) {\n  const posiciones: number[] = [];\n  for (let i = 0; i < n; i++) posiciones.push(i);\n  return posiciones;\n}\n";
        assert!(corre(local).is_empty(), "el array local no es una cola: {:?}", corre(local));
        let modulo = "const eventos: string[] = [];\nexport function llega(e: string) {\n  eventos.push(e);\n}\n";
        assert_eq!(corre(modulo).len(), 1);
        // Un array con sangría vive dentro de un método o de un bloque: no es el búfer del módulo.
        let metodo = "class A {\n  scan(x: number[]) {\n    const r: number[] = [];\n    for (const i of x) r.push(i);\n    return r;\n  }\n}\n";
        assert!(corre(metodo).is_empty(), "el array del método no es una cola: {:?}", corre(metodo));
    }
}
