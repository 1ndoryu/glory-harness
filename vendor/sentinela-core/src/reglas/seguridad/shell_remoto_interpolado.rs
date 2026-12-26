/*! `shell-remoto-interpolado`: una orden remota (ssh/session/sftp `execute`) armada con datos.

[por que es otra regla] `shell-interpolado` mira el shell local; aqui el peligro es la cadena que
viaja a otra maquina y se interpreta alli. `sh_quote(...)` sobre cada dato la hace segura y exime;
una constante en MAYUSCULAS (lista blanca de columnas) tambien pasa. SG-121. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static SSH_EXECUTE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(ssh|session|sftp)\s*\.\s*execute\s*\(")
});

/// ¿La ventana mete un dato crudo: `${}`, `+ variable` o placeholder de `format!` no constante?
fn dato_crudo(ventana: &str) -> bool {
    if ventana.contains("${") { return true; }
    let mut resto = ventana;
    while let Some(pos) = resto.find('+') {
        let tras = resto[pos + 1..].trim_start();
        let primero = tras.chars().next().unwrap_or(' ');
        if primero.is_ascii_alphabetic() || primero == '_' { return true; }
        resto = &resto[pos + 1..];
    }
    if !ventana.contains("format!(") { return false; }
    let mut resto = ventana;
    while let Some(ini) = resto.find('{') {
        let tras = &resto[ini + 1..];
        if let Some(mas) = tras.strip_prefix('{') { resto = mas; continue; }
        let Some(fin) = tras.find('}') else { break };
        let dentro = tras[..fin].trim();
        let nombre = dentro.split([':', '.']).next().unwrap_or("");
        let es_constante = nombre.chars().any(|c| c.is_ascii_uppercase())
            && nombre.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
        if !es_constante { return true; }
        resto = &tras[fin + 1..];
    }
    false
}

pub struct ShellRemotoInterpolado;

impl Regla for ShellRemotoInterpolado {
    fn nombre(&self) -> &'static str { "shell-remoto-interpolado" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Orden remota (ssh execute) con datos sin escapar" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(patron) = SSH_EXECUTE.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.con_cadenas.split('\n').collect();
        let mut salida = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let ln = i + 1;
            if apoyo::es_definicion_de_patron(l) || e.en_test(ln) || !patron.is_match(l) { continue; }
            let hasta = (i + 4).min(lineas.len());
            let ventana = lineas[i..hasta].join("\n");
            if dato_crudo(&ventana) && !ventana.contains("sh_quote(") && !apoyo::suprimida(ruta, vista, self.nombre(), ln) {
                salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                    "orden remota con datos sin escapar; usa sh_quote por dato o una allowlist"));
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
        ShellRemotoInterpolado.analizar("a.rs", &Vista::nueva(crate::lenguaje::Lenguaje::Rust, texto.to_owned())).len()
    }

    /// SG-121: format! con dato dispara; sh_quote, constante y literal pasan.
    #[test]
    fn sg121_ssh_execute_con_datos_dispara_y_sh_quote_pasa() {
        assert_eq!(cuenta("ssh.execute(&format!(\"ls {dir}\"));\n"), 1);
        assert_eq!(cuenta("session.execute(&format!(\"cat {}\", f));\n"), 1);
        assert_eq!(cuenta("ssh.execute(&format!(\"ls {}\", sh_quote(dir)));\n"), 0);
        assert_eq!(cuenta("ssh.execute(\"ls -la\");\n"), 0);
        assert_eq!(cuenta("ssh.execute(&format!(\"ls {COLUMNAS}\"));\n"), 0);
        assert_eq!(cuenta("ssh.execute(\n    &format!(\"ls {d}\"),\n);\n"), 1);
    }
}
