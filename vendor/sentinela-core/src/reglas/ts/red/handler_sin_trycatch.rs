/*! `handler-sin-trycatch`: un manejador de petición que no captura nada.

[por que] En un handler HTTP, una excepción sin capturar sale como 500 sin cuerpo propio: el
cliente no sabe qué pasó y el log del servidor se queda con la traza cruda. Un `try/catch` (o un
envoltorio `asyncHandler`) convierte el fallo en una respuesta con sentido.

Se reconoce el handler por su firma (`(req, res)`, `(request, reply)`, rutas Express/Hono) y se
exige que el cuerpo tenga `try` o `catch` en algún punto. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Firma de manejador: dos parámetros con nombre, el primero de petición o el segundo de respuesta.
static FIRMA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(async\s+)?function\b[^()]*\(\s*(req|request|ctx|c)\b[^,]*,\s*(res|reply|response|ctx)\b")
});
/// Manejador pasado como valor: `app.get('/', async (req, res) => {`.
static FLECHA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\(\s*(req|request|c)\b[^,]*,\s*(res|reply|response|ctx)\b[^)]*\)\s*=>")
});
/// Lo que el manejador hace con el fallo en vez de dejarlo escapar.
static PROTEGE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(try\s*\{|asyncHandler|withErrorHandling|catchAsync|\.catch\s*\()")
});
/// Un manejador síncrono que solo responde (`res.status(401).json(…)`) no puede rechazar: no hay
/// promesa que capturar. Sin `await`, `.then` ni `async`, la falta de `try/catch` no es deuda.
static ASINCRONO: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\b(await|async|\.then\s*\()"));

pub struct HandlerSinTrycatch;

impl Regla for HandlerSinTrycatch {
    fn nombre(&self) -> &'static str { "handler-sin-trycatch" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Handler HTTP sin `try/catch` ni envoltorio" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(firma), Some(flecha), Some(protege)) = (FIRMA.as_ref(), FLECHA.as_ref(), PROTEGE.as_ref())
        else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            let ln = i + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) { continue; }
            if !firma.is_match(linea) && !flecha.is_match(linea) { continue; }
            // Cuerpo: desde la llave de esta línea (o la siguiente) hasta su cierre.
            let desde = if linea.contains('{') { i } else { i + 1 };
            let hasta = apoyo::fin_de_bloque(&lineas, desde).unwrap_or(desde);
            if apoyo::alguna(&lineas, desde, hasta, protege) { continue; }
            if !ASINCRONO.as_ref().is_some_and(|r| apoyo::alguna(&lineas, desde, hasta, r)) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "handler sin `try/catch`: el fallo sale como 500 sin mensaje propio"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        HandlerSinTrycatch.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Un ayudante que solo contesta 401 no rechaza; un handler `async` sí puede.
    #[test]
    fn el_ayudante_sincrono_calla_y_el_handler_async_dispara() {
        let sano = "export function requireAdmin(req: Request, res: Response): boolean {\n  if (clave(req)) return true;\n  res.status(401).json({ error: 'no' });\n  return false;\n}\n";
        assert_eq!(cuenta(sano), 0);
        let roto = "function handler(req: Request, res: Response) {\n  const datos = await leer();\n  res.json(datos);\n}\n";
        assert_eq!(cuenta(roto), 1);
    }
}
