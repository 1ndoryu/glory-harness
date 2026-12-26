/*! `clone-bajo-lock-rs`: copia del contenido protegido mientras se tiene el candado.

[por que] Clonar la estructura entera dentro del lock mantiene el candado durante una operación
proporcional al tamaño que no lo necesita, y los lectores esperan. `Arc::clone`, que es barato, no
cuenta. Se sigue la variable del guard por bloques. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `[^;{]*` impide cruzar una llave: `let valor = { *estado.lock()… }` no guarda el guard.
static GUARD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"let\s+(?:mut\s+)?([a-zA-Z_][a-zA-Z0-9_]*)\s*=\s*[^;{]*\.(lock|read|write)\(\)")
});

pub struct CloneBajoLock;

/// Primer guard vivo cuyo contenido se clona en la línea; `Arc::clone` es barato y no cuenta.
fn clon_bajo_lock(vivos: &[(String, i32)], linea: &str) -> Option<String> {
    if linea.contains("Arc::clone") { return None; }
    vivos.iter()
        .map(|(nombre, _)| nombre)
        .find(|nombre| !sombreado(nombre, linea) && linea.contains(&format!("{nombre}.clone()")))
        .cloned()
}

/// ¿La línea rebindea `nombre` como parámetro de un cierre antes de clonarlo?
///
/// `let n = original_nombre.lock().map(|n| n.clone())`: el `.clone()` es del parámetro del cierre,
/// no del guard que se llama igual. Sin esta mirada, el nombre repetido atribuía la copia al candado.
fn sombreado(nombre: &str, linea: &str) -> bool {
    let Some(clon) = linea.find(&format!("{nombre}.clone()")) else { return false };
    let Some(abre) = linea.find('|') else { return false };
    let resto = linea.get(abre + 1..clon).unwrap_or("");
    let Some(fin) = resto.find('|') else { return false };
    resto[..fin].split(',').any(|p| p.split(':').next().unwrap_or("").trim() == nombre)
}

impl Regla for CloneBajoLock {
    fn nombre(&self) -> &'static str { "clone-bajo-lock-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`.clone()` del contenido mientras se tiene el lock" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(guard) = GUARD.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let mut vivos: Vec<(String, i32)> = Vec::new();
        let mut nivel = 0i32;
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            let ln = i + 1;
            // [por que el nivel se cuenta antes] Un guard nace en el nivel que ya abrió su bloque;
            // contarlo después lo dejaba en el nivel de fuera y `retain` lo mataba en la misma
            // línea de la declaración.
            nivel += linea.matches('{').count() as i32 - linea.matches('}').count() as i32;
            if let Some(nombre) = guard.captures(linea).and_then(|c| c.get(1)) {
                vivos.push((nombre.as_str().to_owned(), nivel));
            }
            let reportable = !e.en_test(ln) && !apoyo::suprimida(ruta, vista, self.nombre(), ln);
            if let (true, Some(nombre)) = (reportable, clon_bajo_lock(&vivos, linea)) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    format!("`{nombre}.clone()` bajo lock; clona después de soltarlo")));
            }
            // Sigue vivo mientras su bloque siga abierto.
            vivos.retain(|(_, n)| nivel >= *n);
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El `.clone()` del parámetro de un cierre con el mismo nombre que el guard no es del guard.
    #[test]
    fn el_nombre_repetido_en_un_cierre_no_es_el_guard() {
        assert!(sombreado("n", "let n = m.lock().map(|n| n.clone()).unwrap_or_default();"));
        assert!(!sombreado("n", "let n = m.lock().map(|o| o.clone()).unwrap_or_default();"));
        assert!(!sombreado("n", "let n = m.lock().unwrap(); let v = n.clone();"));
    }

    /// Con el nombre sombreado no se reporta; con el guard de verdad delante sí.
    #[test]
    fn el_cierre_sombreado_calla_y_el_guard_real_salta() {
        let mut vivos = vec![("n".to_owned(), 0)];
        assert_eq!(clon_bajo_lock(&vivos, "let a = n.lock().map(|n| n.clone()).unwrap_or_default();"), None);
        vivos = vec![("m".to_owned(), 0)];
        assert_eq!(clon_bajo_lock(&vivos, "let a = m.clone();").as_deref(), Some("m"));
    }
}
