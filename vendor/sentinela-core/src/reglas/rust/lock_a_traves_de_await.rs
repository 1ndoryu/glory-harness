/*! `lock-a-traves-await-rs`: un guard síncrono que sigue vivo al llegar a `.await`.

[por que es un bug real] `MutexGuard` no es `Send`; en un `tokio` multiservidor eso o no compila o
retiene el lock durante toda la espera de E/S y serializa a los demás. Se sigue la variable del
guard por bloques: fuera del bloque donde nació, ya se soltó. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `[^;{]*` impide cruzar una llave: `let valor = { *estado.lock()… }` copia el valor y NO guarda
/// el guard, así que no retiene el candado.
static GUARD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"let\s+(?:mut\s+)?([a-zA-Z_][a-zA-Z0-9_]*)\s*=\s*[^;{]*\.(lock|read|write)\(\)")
});
static HAY_ASYNC: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\basync\s+(fn|move|block)\b|tokio::main")
});

pub struct LockATravesDeAwait;

impl Regla for LockATravesDeAwait {
    fn nombre(&self) -> &'static str { "lock-a-traves-await-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "Guard de lock retenido al llegar a un `.await`" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(guard), Some(es_async)) = (GUARD.as_ref(), HAY_ASYNC.as_ref()) else { return Vec::new() };
        if !es_async.is_match(&vista.codigo) { return Vec::new(); }
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let mut vivos: Vec<(String, i32)> = Vec::new();
        let mut nivel = 0i32;
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            let ln = i + 1;
            // El nivel se cuenta antes de registrar el guard: nace dentro del bloque que ya abrió
            // su línea (contarlo después lo mataba en la misma declaración).
            nivel += linea.matches('{').count() as i32 - linea.matches('}').count() as i32;
            let nacido_aqui = guard.captures(linea).and_then(|c| c.get(1)).map(|c| c.as_str().to_owned());
            if let Some(nombre) = nacido_aqui.clone() {
                vivos.push((nombre, nivel));
            }
            // [por que se salta la línea de nacimiento] `let g = m.lock().await;` tiene un `.await`
            // que es la propia adquisición: el guard no existe antes ni se retiene durante una
            // espera de E/S. Marcarlo culpaba al idioma, no al bug.
            if nacido_aqui.is_none() && !vivos.is_empty() && linea.contains(".await") && !e.en_test(ln)
                && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            {
                let nombres: Vec<&str> = vivos.iter().map(|(n, _)| n.as_str()).collect();
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    format!("`{}` sigue vivo al await; suelta el lock antes", nombres.join("`, `"))));
                vivos.clear();
            }
            vivos.retain(|(_, n)| nivel >= *n);
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        LockATravesDeAwait.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// Adquirir con `.lock().await` no es retener; retenerlo y luego esperar, sí.
    #[test]
    fn la_adquisicion_no_es_retencion_y_el_await_posterior_dispara() {
        let correcto = "async fn a(m: Arc<Mutex<u8>>) {\n    let guard = m.lock().await;\n    println!(\"{}\", *guard);\n}\n";
        assert_eq!(cuenta(correcto), 0);
        let malo = "async fn b(m: Arc<Mutex<u8>>) {\n    let guard = m.lock().await;\n    otra().await;\n}\n";
        assert_eq!(cuenta(malo), 1);
    }
}
