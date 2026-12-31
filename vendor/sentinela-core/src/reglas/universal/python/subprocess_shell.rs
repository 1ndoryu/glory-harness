/*! `subprocess-shell`: `subprocess` con `shell=True` entrega la orden al shell del sistema.

[por que solo Python] `subprocess.run(..., shell=True)` pasa la cadena al shell: cualquier dato
de la orden se interpreta como sintaxis (`;`, `|`, `$()`). La lista de argumentos con el valor por
defecto (`shell=False`) evita la inyección. Es la recomendación S602 de ruff, que solo marca con
`--select S`. Se mira `vista.codigo` (comentarios y cadenas en blanco), se salta pruebas y se
respeta `sentinela-ok`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::lenguaje::Lenguaje;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// El argumento literal `shell=True` en una llamada.
static SHELL_VERDADERO: LazyLock<Option<Regex>> =
    LazyLock::new(|| apoyo::compilar(r"\bshell\s*=\s*True\b"));
/// La llamada a un programa externo: `subprocess.*` o una de sus funciones sueltas.
static LLAMADA_SUBPROCESS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\bsubprocess\b|\b(Popen|run|call|check_call|check_output)\s*\(")
});

pub struct SubprocessShell;

impl Regla for SubprocessShell {
    fn nombre(&self) -> &'static str { "subprocess-shell" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "`subprocess` con `shell=True` ejecuta la orden en un shell" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if vista.lenguaje != Lenguaje::Py {
            return Vec::new();
        }
        let (Some(shell), Some(llamada)) = (SHELL_VERDADERO.as_ref(), LLAMADA_SUBPROCESS.as_ref()) else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        if e.es_test {
            return Vec::new();
        }
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            if !shell.is_match(linea) {
                continue;
            }
            let ln = i + 1;
            if e.en_test(ln) || apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                continue;
            }
            // La llamada puede abrirse en la misma línea o hasta 3 antes (`subprocess.run(\n ...`).
            let desde = i.saturating_sub(3);
            if !llamada.is_match(&lineas[desde..=i].join("\n")) {
                continue;
            }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "`subprocess` con `shell=True`: la orden pasa por el shell y los datos se interpretan"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        SubprocessShell.analizar("scripts/tarea.py", &Vista::nueva(Lenguaje::Py, texto.to_owned())).len()
    }

    #[test]
    fn py_shell_verdadero_dispara_en_una_y_varias_lineas() {
        assert_eq!(cuenta("import subprocess\nsubprocess.run(cmd, shell=True)\n"), 1);
        assert_eq!(cuenta("import subprocess\nsubprocess.check_output(\n    cmd,\n    shell = True,\n)\n"), 1);
        assert_eq!(cuenta("from subprocess import Popen\nPopen(cmd, shell=True)\n"), 1);
    }

    #[test]
    fn py_shell_falso_o_sin_subprocess_calla() {
        assert_eq!(cuenta("import subprocess\nsubprocess.run(cmd, shell=False)\n"), 0);
        assert_eq!(cuenta("import subprocess\nsubprocess.run(cmd, check=True)\n"), 0);
        assert_eq!(cuenta("import subprocess\nsubprocess.run(['ls', '-la'])\n"), 0);
        assert_eq!(cuenta("otra(shell=True)\n"), 0);
        assert_eq!(cuenta("x = 'subprocess.run(cmd, shell=True)'\n"), 0);
        assert_eq!(cuenta("# subprocess.run(cmd, shell=True)\n"), 0);
    }

    #[test]
    fn py_fuera_de_python_en_prueba_o_con_sentinela_ok_calla() {
        let rs = Vista::nueva(Lenguaje::Rust, "subprocess.run(cmd, shell=True)\n".to_owned());
        assert!(SubprocessShell.analizar("a.rs", &rs).is_empty());
        let prueba = Vista::nueva(Lenguaje::Py, "subprocess.run(cmd, shell=True)\n".to_owned());
        assert!(SubprocessShell.analizar("tests/test_tarea.py", &prueba).is_empty());
        let suave = Vista::nueva(Lenguaje::Py,
            "subprocess.run(cmd, shell=True)  # sentinela-ok(subprocess-shell): motivo suficientemente largo\n".to_owned());
        assert!(SubprocessShell.analizar("scripts/tarea.py", &suave).is_empty());
    }
}
