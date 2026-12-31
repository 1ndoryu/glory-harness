/*! `except-desnudo`: un `except:` sin tipo atrapa todo, también `KeyboardInterrupt` y `SystemExit`.

[por que solo Python] En Python `except:` equivale a `except BaseException:`: se come la señal de
parada del usuario y cualquier error de programación. `except Exception:` deja subir las dos que
deben seguir subiendo. Es la recomendación E722 de ruff. Se mira `vista.codigo` (comentarios en
blanco), se salta pruebas y se respeta `sentinela-ok`. */

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

pub struct ExceptDesnudo;

impl Regla for ExceptDesnudo {
    fn nombre(&self) -> &'static str { "except-desnudo" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`except:` sin tipo atrapa todo, incluso KeyboardInterrupt" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if vista.lenguaje != Lenguaje::Py {
            return Vec::new();
        }
        let e = vista.estructura(ruta);
        if e.es_test {
            return Vec::new();
        }
        let mut salida = Vec::new();
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            if apoyo::except_py(linea).is_none() {
                continue;
            }
            // `except:` desnudo: nada entre la palabra y los dos puntos (`except Exception:` no).
            let t = linea.trim_start();
            let tras = t.get("except".len()..).unwrap_or("");
            let antes_de_dos_puntos = tras.split(':').next().unwrap_or("");
            if !antes_de_dos_puntos.trim().is_empty() {
                continue;
            }
            let ln = i + 1;
            if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                continue;
            }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "`except:` atrapa todo (incluida KeyboardInterrupt); captura la excepción esperada"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        ExceptDesnudo.analizar("scripts/tarea.py", &Vista::nueva(Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_el_except_desnudo_dispara() {
        assert_eq!(cuenta("try:\n    riesgo()\nexcept:\n    print('fallo')\n"), 1);
        assert_eq!(cuenta("try:\n    riesgo()\nexcept:  # sin tipo\n    print('fallo')\n"), 1);
    }

    #[test]
    fn py_el_except_con_tipo_calla() {
        assert_eq!(cuenta("try:\n    riesgo()\nexcept Exception as e:\n    print(e)\n"), 0);
        assert_eq!(cuenta("try:\n    riesgo()\nexcept (ValueError, KeyError):\n    print('x')\n"), 0);
        assert_eq!(cuenta("try:\n    riesgo()\nexcept* ValueError:\n    print('x')\n"), 0);
    }

    #[test]
    fn py_fuera_de_python_en_prueba_o_con_sentinela_ok_calla() {
        let rs = Vista::nueva(Lenguaje::Rust, "try:\n    riesgo()\nexcept:\n    print('x')\n".to_owned());
        assert!(ExceptDesnudo.analizar("a.rs", &rs).is_empty());
        let prueba = Vista::nueva(Lenguaje::Py, "try:\n    riesgo()\nexcept:\n    print('x')\n".to_owned());
        assert!(ExceptDesnudo.analizar("tests/test_tarea.py", &prueba).is_empty());
        let suave = Vista::nueva(Lenguaje::Py,
            "try:\n    riesgo()\nexcept:  # sentinela-ok(except-desnudo): motivo suficientemente largo\n    print('x')\n".to_owned());
        assert!(ExceptDesnudo.analizar("scripts/tarea.py", &suave).is_empty());
    }
}
