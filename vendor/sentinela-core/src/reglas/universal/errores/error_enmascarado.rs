/*! `error-enmascarado`: un `catch` que responde como si hubiera ido bien.

[por que importa más que el vacío] El vacío deja seguir el error; éste lo convierte en un dato
plausible (`return []`, `return null`, `return true`) y el fallo se descubre en producción. No se
marca `throw`, `return { error }` ni `return Promise.reject`: ésos sí declaran el fallo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::estructura::Estructura;
use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `return` inmediato con un literal de éxito dentro del cuerpo del `catch`.
///
/// [por que no está `false`] `return false` es la forma normal de decir «no se pudo»: cuenta el
/// fallo, no lo esconde. Marcarlo hacía que cada `catch` que devolvía un booleano saliera como
/// enmascarado aunque además registrara el error.
static EXITO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\breturn\s+(true|\[\]|null|undefined|0)\s*;?")
});

/// Lo que deja constancia del fallo para el usuario o el log.
static REPORTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(setError|setFallo|setErrorMsg|toast|console\.|logger|warn|log\.error|\.error\s*:|error\s*:)")
});

/// Respuesta HTTP que declara el fallo: `res.writeHead(502, …)`, `res.status(400)`, `sendStatus(500)`.
static RESPUESTA_ERROR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?:writeHead|status|sendStatus)\s*\(\s*[45]\d\d")
});

/// [SG-213] `return` de éxito en Python (`True`, `[]`, `{}`, `None`, `0`); `return False` no.
/// El `\b` final va por alternativa: tras `]` o `}` no hay frontera de palabra.
static EXITO_PY: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\breturn\s+(True\b|\[\]|\{\}|None\b|0\b)")
});

/// [SG-213] Lo que deja constancia del fallo en Python: log, print, warnings o traza.
static REPORTA_PY: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(print\s*\(|logging\.|logger\.|\.warn|warnings\.|traceback|setError|toast)")
});

pub struct ErrorEnmascarado;

impl Regla for ErrorEnmascarado {
    fn nombre(&self) -> &'static str { "error-enmascarado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`catch` que devuelve un valor de éxito" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if vista.lenguaje == Lenguaje::Py {
            return analizar_py(ruta, vista);
        }
        let Some(exito) = EXITO.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        let mut estado = Estado::default();
        for (i, linea) in lineas.iter().enumerate() {
            let reportable = |l: &str, ln: usize| es_exito_reportable(ruta, vista, e, exito, l, ln);
            if let Avance::Reportar { linea_catch } = estado.avanzar(linea, i, reportable) {
                // Un `.catch` que devuelve un valor para un caso y relanza el resto no esconde
                // nada: el `throw` de las líneas siguientes lo declara.
                // El `throw` puede estar antes del `return` (relanzar lo que no es el caso
                // esperado) o después.
                let relanza = lineas.iter().skip(i + 1).take(3).any(|l| l.trim_start().starts_with("throw"))
                    || lineas.iter().take(i + 1).skip(linea_catch.saturating_sub(1))
                        .any(|l| l.contains("throw "))
                    || linea.contains("throw");
                if relanza { continue; }
                // Un `catch` que contesta con un código de error declara el fallo al cliente: el
                // `return true` de después dice «ya respondí», no «salió bien».
                let responde_error = lineas.iter()
                    .take(i + 1).skip(linea_catch.saturating_sub(1))
                    .any(|l| RESPUESTA_ERROR.as_ref().is_some_and(|r| r.is_match(l)));
                if responde_error { continue; }
                // Un `catch` que deja el fallo a la vista del usuario o en el log no lo esconde:
                // `setError(…)`, `toast(…)`, `console.error(…)` y sus equivalentes.
                let reporta = lineas.iter()
                    .take(i + 1).skip(linea_catch.saturating_sub(1))
                    .any(|l| REPORTA.as_ref().is_some_and(|r| r.is_match(l)));
                if reporta { continue; }
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                    format!("el `catch` de la línea {linea_catch} responde como si no hubiera fallado")));
            }
        }
        salida
    }
}

/// Dónde está el recorrido: dentro de un `catch` o fuera, y en qué nivel de llaves.
#[derive(Default)]
struct Estado {
    /// Línea del `catch` abierto, mientras se recorre su cuerpo.
    dentro_desde: Option<usize>,
    nivel: i32,
}

enum Avance {
    Nada,
    /// El `catch` de esa línea respondió como un éxito en la línea actual.
    Reportar { linea_catch: usize },
}

impl Estado {
    /// Avanza una línea del archivo; `reportable` decide si el éxito de esa línea se reporta.
    fn avanzar(&mut self, linea: &str, i: usize, reportable: impl Fn(&str, usize) -> bool) -> Avance {
        if let Some(ini) = self.dentro_desde {
            if !reportable(linea, i + 1) {
                // Sigue dentro: se cuenta el nivel y se sale cuando el bloque cierra.
                self.nivel += llaves(linea);
                if self.nivel <= 0 { self.dentro_desde = None; }
                return Avance::Nada;
            }
            self.dentro_desde = None;
            return Avance::Reportar { linea_catch: ini };
        }
        if let Some((nivel, dentro)) = apertura_de_catch(linea, i) {
            self.nivel = nivel;
            self.dentro_desde = dentro;
        }
        Avance::Nada
    }
}

fn llaves(linea: &str) -> i32 {
    linea.matches('{').count() as i32 - linea.matches('}').count() as i32
}

/// ¿La línea de dentro del `catch` devuelve el éxito y esa línea se reporta?
fn es_exito_reportable(
    ruta: &str, vista: &Vista, e: &Estructura, exito: &Regex, linea: &str, ln: usize,
) -> bool {
    exito.is_match(linea)
        && !e.en_test(ln)
        && !apoyo::suprimida(ruta, vista, "error-enmascarado", ln)
}

/// Si la línea abre un `catch`, su nivel de llaves de partida y la línea del cuerpo, si sigue.
fn apertura_de_catch(linea: &str, i: usize) -> Option<(i32, Option<usize>)> {
    let cola = linea.get(linea.find("catch")?..).unwrap_or("");
    let abre = cola.find('{')?;
    let resto = cola.get(abre + 1..).unwrap_or("");
    let nivel = 1 + resto.matches('{').count() as i32 - resto.matches('}').count() as i32;
    Some((nivel, (nivel > 0).then_some(i + 1)))
}

/// [SG-213] Variante Python: `except` (por indentación) cuyo cuerpo devuelve un valor de éxito
/// sin relanzar (`raise`) ni reportar el fallo (log/print/warnings).
fn analizar_py(ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
    let Some(exito) = EXITO_PY.as_ref() else { return Vec::new() };
    let e = vista.estructura(ruta);
    let lineas: Vec<&str> = vista.codigo.split('\n').collect();
    let mut salida = Vec::new();
    for (i, linea) in lineas.iter().enumerate() {
        let Some(cabeza) = apoyo::except_py(linea) else { continue };
        let ln_except = i + 1;
        if e.en_test(ln_except) { continue; }
        let cuerpo = apoyo::cuerpo_py(&lineas, i, cabeza.indent);
        let reporta = cuerpo.iter().any(|(_, l)| REPORTA_PY.as_ref().is_some_and(|r| r.is_match(l)));
        if reporta || cuerpo.iter().any(|(_, l)| l.trim_start().starts_with("raise")) { continue; }
        let exito_ln = cuerpo.iter().find(|(_, l)| exito.is_match(l)).map(|(n, _)| *n)
            .or_else(|| exito.is_match(cabeza.resto).then_some(ln_except));
        let Some(ln) = exito_ln else { continue };
        if apoyo::suprimida(ruta, vista, self::NOMBRE, ln) { continue; }
        salida.push(Hallazgo::nuevo(self::NOMBRE, ruta, ln,
            format!("el `except` de la línea {ln_except} responde como si no hubiera fallado")));
    }
    salida
}

const NOMBRE: &str = "error-enmascarado";

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        ErrorEnmascarado.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Devolver «no se pudo» no es esconder el fallo; devolver «todo bien», sí.
    #[test]
    fn el_return_false_calla_y_el_true_dispara() {
        let fallo = "try {\n  a();\n} catch (e) {\n  log.error(e);\n  return false;\n}\n";
        assert_eq!(cuenta(fallo), 0);
        let exito = "try {\n  a();\n} catch (e) {\n  return true;\n}\n";
        assert_eq!(cuenta(exito), 1);
        let vacio = "try {\n  a();\n} catch (e) {\n  return [];\n}\n";
        assert_eq!(cuenta(vacio), 1);
        let relanza = "const m = await lstat(p).catch(error => {\n  if (error?.code === 'ENOENT') return null;\n  throw error;\n});\n";
        assert_eq!(cuenta(relanza), 0);
    }

    /// Relanzar lo que no es el caso esperado declara el fallo antes del `return`.
    #[test]
    fn el_catch_que_relanza_antes_del_return_calla() {
        let texto = "try {\n  a();\n} catch (error) {\n  if (!(error instanceof Ayuda)) throw error;\n  return 0;\n}\n";
        assert_eq!(cuenta(texto), 0);
    }

    /// Dejar el fallo a la vista (`setError(…)`) o en el log no es esconderlo.
    #[test]
    fn el_catch_que_reporta_el_fallo_calla() {
        let texto = "try {\n  a();\n} catch (e) {\n  setError('No se pudo.');\n  return null;\n}\n";
        assert_eq!(cuenta(texto), 0);
        let callado = "try {\n  a();\n} catch (e) {\n  return null;\n}\n";
        assert_eq!(cuenta(callado), 1);
    }

    /// Responder con un código de error declara el fallo: el `return true` no lo esconde.
    #[test]
    fn el_catch_que_contesta_con_error_no_enmascara() {
        let texto = "try {\n  raw = await readBody(req);\n} catch (error) {\n  res.writeHead(400, {});\n  res.end(aviso);\n  return true;\n}\n";
        assert_eq!(cuenta(texto), 0);
    }

    fn cuenta_py(texto: &str) -> usize {
        ErrorEnmascarado.analizar("tarea.py", &Vista::nueva(crate::lenguaje::Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_el_except_que_devuelve_exito_sin_reportar_dispara() {
        let exito = "try:\n    leer()\nexcept Exception:\n    return True\n";
        assert_eq!(cuenta_py(exito), 1);
        let lista = "try:\n    leer()\nexcept ValueError as e:\n    return []\n";
        assert_eq!(cuenta_py(lista), 1);
        let falso = "try:\n    leer()\nexcept Exception:\n    return False\n";
        assert_eq!(cuenta_py(falso), 0, "return False cuenta el fallo, no lo esconde");
    }

    #[test]
    fn py_el_except_que_relanza_o_reporta_calla() {
        let relanza = "try:\n    leer()\nexcept KeyError:\n    if modo == 'x':\n        raise\n    return None\n";
        assert_eq!(cuenta_py(relanza), 0);
        let log = "try:\n    leer()\nexcept Exception as e:\n    logger.error('fallo: %s', e)\n    return None\n";
        assert_eq!(cuenta_py(log), 0);
        let print = "try:\n    leer()\nexcept Exception as e:\n    print(e)\n    return []\n";
        assert_eq!(cuenta_py(print), 0);
        let inline = "try:\n    leer()\nexcept Exception: return True\n";
        assert_eq!(cuenta_py(inline), 1);
    }

    #[test]
    fn py_fuera_de_try_o_en_pruebas_no_dispara() {
        assert_eq!(cuenta_py("def f():\n    return True\n"), 0);
        let con_supresion = "try:\n    leer()\nexcept Exception:  # sentinela-ok(error-enmascarado): el llamador reintenta con otro proveedor\n    return True\n";
        assert_eq!(cuenta_py(con_supresion), 0);
    }
}
