/*! `shell-interpolado`: un comando de shell armado con datos.

[por que exige las tres cosas] Lanzar `git status` con argumentos literales es normal; lanzar
`sh -c` con una cadena que trae una variable es una inyeccion de comandos. Solo cuenta cuando hay
shell del sistema, flag de interpretacion (`-c`/`-Command`/`/C`) e interpolacion en la misma ventana.

SG-121: la ventana cubre varias lineas (un `Command::new(` multilinea), el ancla ya no exige el
nombre al final de la linea (perdia `powershell`/`pwsh`), `-ExecutionPolicy Bypass` dispara por si
solo y `sh_quote(...)` exime. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// El binario de shell en cualquier posicion de la ventana: cadena entrecomillada o palabra.
static SHELL_SISTEMA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?i)(["'][^"']*\b(sh|bash|dash|zsh|powershell|pwsh|cmd(\.exe)?)\b[^"']*["']|\b(sh|bash|dash|zsh|powershell|pwsh)\b)"#)
});
/// El flag que interpreta la cadena como programa: `-c`, `-Command` o `/C`.
static FLAG_C: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?i)(["'\s]|^)-c(["'\s,)\]]|$)|-command\b|/c(["'\s,)]|$)"#)
});
static INTERPOLACION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(\$\{|\+\s*[a-zA-Z_$]|format!|\.arg\(\s*[a-zA-Z_])")
});

pub struct ShellInterpolado;

impl Regla for ShellInterpolado {
    fn nombre(&self) -> &'static str { "shell-interpolado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Comando de shell con datos interpolados" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(shell), Some(flag_c), Some(interp)) =
            (SHELL_SISTEMA.as_ref(), FLAG_C.as_ref(), INTERPOLACION.as_ref())
        else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.con_cadenas.split('\n').collect();
        let mut salida = Vec::new();
        let mut ultima_ancla: Option<usize> = None;
        for (i, l) in lineas.iter().enumerate() {
            let ln = i + 1;
            if apoyo::es_definicion_de_patron(l) || e.en_test(ln) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let baja = l.to_ascii_lowercase();
            // sentinela-ok(shell-interpolado): es el detector de la regla; la cadena es un literal, no un comando
            let bypass = baja.contains("-executionpolicy") && baja.contains("bypass");
            let desde = i.saturating_sub(2);
            let hasta = (i + 6).min(lineas.len());
            let ventana = lineas[desde..hasta].join("\n");
            let ancla = shell.is_match(l) || l.contains("Command::new(");
            // SG-121: un mismo constructo multilinea no se cuenta dos veces (Command::new y su shell).
            let ancla_nueva = ancla && ultima_ancla.is_none_or(|u| ln - u > 5);
            if ancla { ultima_ancla = Some(ln); }
            let peligrosa = ancla_nueva && shell.is_match(&ventana) && flag_c.is_match(&ventana) && interp.is_match(&ventana) && !ventana.contains("sh_quote(");
            if bypass || peligrosa {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "shell con datos interpolados; pasa argumentos separados o usa una allowlist"));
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
        ShellInterpolado.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-121: multilinea, powershell/-Command, /C y ExecutionPolicy Bypass disparan; literal y sh_quote pasan.
    #[test]
    fn sg121_multilinea_powershell_y_bypass_disparan() {
        assert_eq!(cuenta("let c = Command::new(\"powershell\").arg(\"-Command\").arg(format!(\"Get-Date {x}\"));\n"), 1);
        assert_eq!(cuenta("let c = Command::new(\n    \"sh\",\n).arg(\"-c\").arg(format!(\"ls {d}\"));\n"), 1);
        assert_eq!(cuenta("let c = Command::new(\"pwsh\").arg(\"/C\").arg(format!(\"ls {d}\"));\n"), 1);
        assert_eq!(cuenta("let c = Command::new(\"powershell\").arg(\"-ExecutionPolicy\").arg(\"Bypass\");\n"), 1);
        assert_eq!(cuenta("let c = Command::new(\"git\").arg(\"status\");\n"), 0);
        assert_eq!(cuenta("let c = Command::new(\"sh\").arg(\"-c\").arg(\"ls -la\");\n"), 0);
        assert_eq!(cuenta("let c = Command::new(\"sh\").arg(\"-c\").arg(format!(\"ls {}\", sh_quote(d)));\n"), 0);
    }
}
