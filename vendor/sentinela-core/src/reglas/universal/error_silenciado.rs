/*! `error-silenciado`: un `catch` vacío que se traga el fallo sin decirlo.

[por que solo vacío] Un `catch` con `console.error` sigue siendo visible; uno vacío hace que el
bug aparezca tres capas más arriba sin rastro. Se busca en `vista.codigo`, no en `con_cadenas`:
allí los comentarios ya están en blanco y un `catch` comentado no cuenta como código. Se respeta
`sentinela-ok`.

[por que una ventana de líneas] `\{[^}]*\}` sobre el archivo entero casaría a través de llaves
anidadas; se comprueba línea a línea con un estado de «catch abierto sin cuerpo». */

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct ErrorSilenciado;

impl Regla for ErrorSilenciado {
    fn nombre(&self) -> &'static str { "error-silenciado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`catch {}` vacío que oculta el error" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        for (i, linea) in lineas.iter().enumerate() {
            let Some(p) = linea.find("catch") else { continue };
            let cola = linea.get(p..).unwrap_or("");
            let Some(abre) = cola.find('{') else { continue };
            // Lo que sigue a `{`: si se cierra aquí y no hay nada, es un catch vacío.
            let tras = cola.get(abre + 1..).unwrap_or("");
            let vacio = match tras.find('}') {
                Some(cierre) => tras.get(..cierre).is_some_and(|c| c.trim().is_empty()),
                // El `}` está en la línea siguiente: basta con que la siguiente sea `}`.
                None => lineas.get(i + 1).is_some_and(|s| s.trim().starts_with('}')),
            };
            let ln = i + 1;
            if vacio && !e.en_test(ln) && !apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln, "el `catch` no deja rastro del fallo"));
            }
        }
        salida
    }
}
