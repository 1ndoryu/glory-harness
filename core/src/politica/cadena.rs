//! [V108] Cadenas seguras `a && b && c`: troceo por `&&` fuera de comillas y
//! clasificación de riesgo por paso. El clasificador de un comando mira el
//! prefijo del texto (`rm -rf /` detrás de `&&` no se vería), así que cada
//! paso se clasifica por separado y manda el nivel máximo.
//!
//! Aquí solo se parte y se clasifica; la jaula del CLI valida cada paso con
//! las mismas reglas que un comando suelto (allowlist, sin shell, crítico) y
//! el ejecutor los corre en secuencia sin abrir ningún shell.

use super::bash_clasificar::{NivelRiesgo, clasificar_comando};

/// Trocea una cadena por `&&` fuera de comillas (un comando suelto devuelve
/// un único paso). No valida: la jaula decide qué pasos se permiten.
#[must_use]
pub fn pasos_comando(comando: &str) -> Vec<&str> {
    let mut pasos = Vec::new();
    let mut comilla: Option<char> = None;
    let mut inicio = 0usize;
    let mut chars = comando.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if let Some(q) = comilla {
            if c == q {
                comilla = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => comilla = Some(c),
            '&' if matches!(chars.peek(), Some((_, '&'))) => {
                chars.next();
                pasos.push(comando[inicio..i].trim());
                inicio = i + 2;
            }
            _ => {}
        }
    }
    pasos.push(comando[inicio..].trim());
    pasos
}

/// Nivel de riesgo de una cadena: el máximo de sus pasos (`&&` fuera de
/// comillas). Un comando suelto da lo mismo que `clasificar_comando`.
#[must_use]
pub fn clasificar_comando_cadena(comando: &str) -> NivelRiesgo {
    pasos_comando(comando)
        .iter()
        .map(|paso| clasificar_comando(paso))
        .max()
        .unwrap_or(NivelRiesgo::Bajo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn parte_por_doble_ampersand_fuera_de_comillas() {
        assert_eq!(pasos_comando("cargo check && cargo test"), vec!["cargo check", "cargo test"]);
        assert_eq!(
            pasos_comando("git commit -m \"a && b\" && git status"),
            vec!["git commit -m \"a && b\"", "git status"]
        );
        assert_eq!(pasos_comando("echo solo"), vec!["echo solo"]);
        assert_eq!(pasos_comando("echo 'x && y'"), vec!["echo 'x && y'"]);
    }

    #[test]
    fn el_riesgo_de_la_cadena_es_el_maximo_por_paso() {
        // El crítico escondido tras `&&` se detecta igual que suelto.
        assert_eq!(clasificar_comando_cadena("cargo test && rm -rf /"), NivelRiesgo::Critico);
        // Dos pasos seguros dan Seguro; uno bajo (cargo) sube el máximo a Bajo.
        assert_eq!(clasificar_comando_cadena("git status && git diff"), NivelRiesgo::Seguro);
        assert_eq!(clasificar_comando_cadena("cargo test && git status"), NivelRiesgo::Bajo);
    }
}
