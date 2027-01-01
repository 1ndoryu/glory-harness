/*! `comparacion-none`: `== None` o `!= None` en vez de `is None` / `is not None`.

[por que solo Python] `==` invoca `__eq__` del objeto: una clase puede devolver algo que no es
`bool`, lanzar o comparar por valor (un `numpy.array` devuelve un array y rompe el `if`). `is`
compara identidad y es lo que pide E711 de ruff. Se mira `vista.codigo` (comentarios y cadenas en
blanco), se salta pruebas y se respeta `sentinela-ok`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::{Hallazgo, Seguridad};
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// `== None`, `!= None`, `None ==` o `None !=`, con `None` como palabra completa.
static COMPARA_NONE: LazyLock<Option<Regex>> =
    LazyLock::new(|| apoyo::compilar(r"(==|!=)\s*None\b|\bNone\s*(==|!=)"));

/// V152: línea corregida para `reemplazo`. El texto enmascarado conserva los desplazamientos
/// del original, así que se sustituye el tramo acertado sobre la línea original y las cadenas
/// o comentarios de la misma línea no se tocan.
fn reemplazo_de(linea_codigo: &str, linea_original: &str) -> Option<String> {
    let patron = COMPARA_NONE.as_ref()?;
    let mut salida = String::new();
    let mut ultimo = 0usize;
    for m in patron.find_iter(linea_codigo) {
        let trozo = m.as_str();
        let nuevo = if trozo.starts_with("==") {
            "is None"
        } else if trozo.starts_with("!=") {
            "is not None"
        } else if trozo.contains("==") {
            "None is"
        } else {
            "None is not"
        };
        salida.push_str(linea_original.get(ultimo..m.start())?);
        salida.push_str(nuevo);
        ultimo = m.end();
    }
    if ultimo == 0 {
        return None;
    }
    salida.push_str(linea_original.get(ultimo..)?);
    Some(salida)
}

pub struct ComparacionNone;

impl Regla for ComparacionNone {
    fn nombre(&self) -> &'static str { "comparacion-none" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`== None` o `!= None` en vez de `is None` / `is not None`" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if vista.lenguaje != Lenguaje::Py {
            return Vec::new();
        }
        let Some(patron) = COMPARA_NONE.as_ref() else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        if e.es_test {
            return Vec::new();
        }
        let originales: Vec<&str> = vista.original.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in vista.codigo.split('\n').enumerate() {
            if !patron.is_match(linea) {
                continue;
            }
            let ln = i + 1;
            if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                continue;
            }
            let mut hallazgo = Hallazgo::nuevo(self.nombre(), ruta, ln,
                "`== None` invoca `__eq__`; compara con `is None` / `is not None`");
            let original = originales.get(i).copied().unwrap_or("").trim_end_matches('\r');
            if let Some(reemplazo) = reemplazo_de(linea, original) {
                hallazgo = hallazgo.con_reemplazo(reemplazo, Seguridad::Seguro);
            }
            salida.push(hallazgo);
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        ComparacionNone.analizar("scripts/tarea.py", &Vista::nueva(Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_igualdad_con_none_dispara() {
        assert_eq!(cuenta("if valor == None:\n    return 0\n"), 1);
        assert_eq!(cuenta("if valor != None:\n    return valor\n"), 1);
        assert_eq!(cuenta("if None == valor:\n    return 0\n"), 1);
        assert_eq!(cuenta("a = x == None\nb = y != None\n"), 2);
    }

    #[test]
    fn py_is_none_y_texto_callan() {
        assert_eq!(cuenta("if valor is None:\n    return 0\n"), 0);
        assert_eq!(cuenta("if valor is not None:\n    return valor\n"), 0);
        assert_eq!(cuenta("if valor == NoneType:\n    pass\n"), 0);
        assert_eq!(cuenta("x = None\n"), 0);
        assert_eq!(cuenta("x = 'a == None'\n"), 0);
        assert_eq!(cuenta("# if valor == None:\n"), 0);
    }

    #[test]
    fn py_fuera_de_python_en_prueba_o_con_sentinela_ok_calla() {
        let rs = Vista::nueva(Lenguaje::Rust, "if valor == None { }\n".to_owned());
        assert!(ComparacionNone.analizar("a.rs", &rs).is_empty());
        let prueba = Vista::nueva(Lenguaje::Py, "if valor == None:\n    return 0\n".to_owned());
        assert!(ComparacionNone.analizar("tests/test_tarea.py", &prueba).is_empty());
        let suave = Vista::nueva(Lenguaje::Py,
            "if valor == None:  # sentinela-ok(comparacion-none): motivo suficientemente largo\n    return 0\n".to_owned());
        assert!(ComparacionNone.analizar("scripts/tarea.py", &suave).is_empty());
    }

    #[test]
    fn v152_reemplazo_corrige_solo_la_comparacion() {
        let uno = |texto: &str| {
            let v = Vista::nueva(Lenguaje::Py, texto.to_owned());
            let hs = ComparacionNone.analizar("scripts/tarea.py", &v);
            assert_eq!(hs.len(), 1, "un hallazgo para {texto:?}");
            hs[0].reemplazo.clone().unwrap_or_default()
        };
        assert_eq!(uno("if valor == None:\n    return 0\n"), "if valor is None:");
        assert_eq!(uno("if valor != None:\n"), "if valor is not None:");
        assert_eq!(uno("if None == valor:\n"), "if None is valor:");
        assert_eq!(uno("if None != valor:\n"), "if None is not valor:");
        assert_eq!(uno("if x == None: s = \"a == None\"  # == None\n"), "if x is None: s = \"a == None\"  # == None");
        let v = Vista::nueva(Lenguaje::Py, "a = x == None\r\nb = y != None\r\n".to_owned());
        let hs = ComparacionNone.analizar("scripts/tarea.py", &v);
        assert_eq!(hs.len(), 2);
        assert_eq!(hs[0].reemplazo.as_deref(), Some("a = x is None"));
        assert_eq!(hs[1].reemplazo.as_deref(), Some("b = y is not None"));
        assert!(hs.iter().all(|h| h.seguridad == Some(Seguridad::Seguro)), "la receta de comparacion-none es segura");
    }
}
