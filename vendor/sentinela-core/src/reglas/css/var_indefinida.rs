/*! `css-var-indefinida`: `var(--x)` donde nada declara `--x`.

[por que siempre error] Un token sin definir no tiene valor de reserva: el navegador descarta la
declaración entera y el estilo desaparece en silencio. No es deuda de estilo, es un bug.

La comprobación es de árbol, no de archivo: el token puede vivir en otro CSS o declararse en
tiempo de ejecución con `setProperty`. Por eso la resuelve el motor una vez, sobre el índice.

[por que un valor de reserva la calla] `var(--x, auto)` no es un bug: el navegador usa `auto` si
nadie declara `--x`, y `--accordion-panel-height` es exactamente eso en el CSS de Radix, que trae
la variable solo mientras el componente está montado. Sin reserva, la declaración desaparece. */

use crate::hallazgo::Hallazgo;
use crate::reglas::css::indice::Indice;

/// Un CSS traído de fuera (`vendor-…`) declara sus tokens con las reglas del framework: `--spacing`
/// lo define Tailwind v4, no el archivo. No es deuda de este taller y se indexa, pero no se reclama.
fn vendido(ruta: &str) -> bool {
    ruta.rsplit('/').next().is_some_and(|a| a.to_ascii_lowercase().starts_with("vendor"))
}

/// Tokens que el framework define fuera del archivo: Tailwind v4 declara `--spacing` y su espacio de
/// nombres `--tw-*` al compilar. El CSS los consume y el árbol no los tiene que declarar.
fn del_framework(token: &str) -> bool {
    token == "--spacing" || token.starts_with("--tw-")
}

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    indice.usos.iter()
        .filter(|uso| !del_framework(&uso.token))
        .filter(|uso| !vendido(&uso.ruta))
        .filter(|uso| !uso.con_reserva)
        .filter(|uso| !indice.declarado(&uso.token))
        .filter(|uso| !indice.suprimida(&uso.ruta, "css-var-indefinida", uso.linea))
        .map(|uso| Hallazgo::nuevo("css-var-indefinida", &uso.ruta, uso.linea,
            format!("`{}` no está declarado en ningún CSS ni por `setProperty`", uso.token)))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::vista::Vista;

    /// `--spacing` y `--tw-*` los define Tailwind v4 al compilar; un token propio sin declarar sí avisa.
    #[test]
    fn los_tokens_del_framework_no_se_marcan() {
        assert!(del_framework("--spacing"));
        assert!(del_framework("--tw-ring-offset"));
        assert!(!del_framework("--spacing-lg"));
        assert!(!del_framework("--colorPeligro"));
    }

    /// El filtro está en `hallazgos`: `--spacing` no se reporta y un token propio sin declarar sí.
    #[test]
    fn la_regla_no_reporta_el_token_del_framework() {
        let mut i = Indice::default();
        i.sumar("a.css", &Vista::nueva(crate::lenguaje::Lenguaje::Css,
            ".a { gap: var(--spacing); color: var(--mio); }\n".to_owned()));
        let hallados: Vec<String> = hallazgos(&i).into_iter().map(|h| h.mensaje).collect();
        assert_eq!(hallados.len(), 1, "{hallados:?}");
        assert!(hallados[0].contains("--mio"), "{hallados:?}");
    }
}
