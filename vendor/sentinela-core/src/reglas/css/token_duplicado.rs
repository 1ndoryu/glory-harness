/*! `css-token-duplicado`: dos tokens con el mismo valor literal en el mismo ámbito.

[por que es deuda] `--azul: #1f6feb` y `--enlace: #1f6feb` son el mismo color con dos nombres: el
primer rediseño cambia uno y el otro se queda atrás. Es el síntoma clásico de un sistema de tokens
que creció por acumulación.

[por que por valor y no por nombre] Un nombre duplicado suele ser un `:root` repetido a propósito
(tema claro/oscuro); el valor duplicado es el que miente. Los tokens sin valor literal (los de
`setProperty`) no se comparan: su valor se decide en ejecución.

[por que dentro del mismo ámbito y archivo] `:root` y `.dark` comparten el nombre y cambian el
valor: es el tema, no una duplicación. Igual dos archivos distintos (`@theme` de Tailwind y la
hoja propia) pueden declarar el mismo valor por razones que el archivo solo no explica. Se compara
lo que de verdad debería ser un único token: dos nombres, mismo valor, mismo bloque, mismo archivo.

[por que se informa una vez por valor] Un tema de shadcn tiene ocho nombres para dos colores: si
cada par fuera un hallazgo, la lista crecería con el número de alias y no con el de colores. Se
informa el primero que repite el valor y los demás del grupo con él. */

use std::collections::{BTreeMap, BTreeSet};

use crate::hallazgo::Hallazgo;
use crate::reglas::css::indice::Indice;

/// Grupo de definiciones con el mismo valor en el mismo archivo y ámbito.
#[derive(Default)]
struct Grupo<'a> {
    tokens: BTreeSet<&'a str>,
    /// Primera definición del grupo: es la que se conserva y la que se nombra.
    primera: Option<(&'a str, usize)>,
}

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    // Clave: (archivo, ámbito, valor). `BTreeMap` para que dos pasadas den el mismo orden.
    let mut grupos: BTreeMap<(&str, &str, &str), Grupo<'_>> = BTreeMap::new();
    for (token, definiciones) in &indice.tokens {
        for definicion in definiciones {
            let Some(valor) = definicion.valor.as_deref() else { continue };
            // Un valor vacío, un `0` o un `var(` cortado no dicen nada que comparar.
            if no_comparable(valor) { continue; }
            let grupo = grupos.entry((definicion.ruta.as_str(), definicion.ambito.as_str(), valor)).or_default();
            grupo.tokens.insert(token.as_str());
            if grupo.primera.is_none() { grupo.primera = Some((definicion.ruta.as_str(), definicion.linea)); }
        }
    }
    let mut salida = Vec::new();
    for ((ruta, _, valor), grupo) in &grupos {
        let Some((_, linea)) = grupo.primera else { continue };
        // Un token repetido a sí mismo (un `:root` partido) no es un alias: es uno solo.
        if grupo.tokens.len() < 2 || indice.suprimida(ruta, "css-token-duplicado", linea) { continue; }
        let lista: Vec<&str> = grupo.tokens.iter().copied().collect();
        salida.push(Hallazgo::nuevo("css-token-duplicado", ruta, linea,
            format!("{} comparten el valor `{valor}`; un solo token basta", lista.join(", "))));
    }
    salida
}

/// ¿El valor no merece comparación: vacío, un cero o una expresión que el regex cortó?
fn no_comparable(valor: &str) -> bool {
    if valor.is_empty() || matches!(valor, "0" | "0px") { return true; }
    // `calc(var(--spacing) * --value(integer))` se corta en el primer `;`/`}` y deja `calc(var(`,
    // un `linear-gradient(` o un `var(` suelto: dos truncamientos iguales no son una duplicación.
    const CORTES: &[&str] = &["var(", "calc(", "linear-gradient(", "radial-gradient(", "clamp("];
    if CORTES.iter().any(|c| valor.ends_with(c)) { return true; }
    // Los valores neutros no son una decisión de diseño que dos tokens deban compartir.
    matches!(valor, "none" | "auto" | "transparent" | "currentcolor" | "inherit" | "initial" | "unset")
}
