/*! `css-valor-hardcoded`: color o tamaño literal donde el proyecto ya tiene tokens.

[por que solo con tokens] Sin un sistema de tokens, un `#fff` es el único camino y marcarlo sería
castigar a todo proyecto pequeño. La regla solo tiene sentido cuando existe contra qué comparar,
y esa condición la da el árbol entero, no el archivo.

[por que estas propiedades] Las directas (`color`, `background`, `font-size`…) deberían venir de
un token siempre. Las abreviadas (`border`, `outline`, `box-shadow`…) mezclan grosor, estilo y
color: ahí solo se reclama el color literal, no la abreviatura entera. `font-family` y
`border-radius` literales también son decisiones de diseño tokenizables (SG-54, Fase 0).

[por que el color literal manda sobre el var()] Un valor mixto (`linear-gradient(var(--a), #fff)`)
contiene `var(` pero decide un color a mano: que un token aparezca no blanquea el literal.

[por que clases arbitrarias de Tailwind solo de color] Medido en MN-Inmobiliaria y RESTAURANTE
(2026-12-23): los colores arbitrarios son escasos (`bg-[#050200]`) y los tamaños (`text-[10px]`)
son la convención del proyecto entero. Se marca el color literal; el tamaño arbitrario queda
fuera, documentado, para no convertir cada archivo tocado en 40 hallazgos.

[por que `allowedValues`] Hay valores que no son un color ni una medida elegida: `transparent`,
`inherit`, `currentColor`, `100%`, `0`… Marcarlos como deuda obligaría a inventar un token para
«ninguno». La lista copia la de VarSense para que el corte no cambie el veredicto. */

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::reglas::apoyo;
use crate::reglas::css::indice::{Indice, Valor};

/// Propiedades directas: cualquier valor que no sea token ni neutro se reclama.
const DIRECTAS: &[&str] = &[
    "color", "background", "background-color", "border-color", "font-size", "fill", "stroke",
];

/// Abreviadas con color: solo se reclama si llevan un color literal dentro.
const CON_COLOR: &[&str] = &[
    "border", "border-top", "border-right", "border-bottom", "border-left", "outline",
    "box-shadow", "background", "background-color", "border-color", "fill", "stroke", "color",
];

/// Valores que no representan una decisión de diseño y no se marcan.
const PERMITIDOS: &[&str] = &[
    "0", "auto", "inherit", "initial", "unset", "none", "100%", "50%", "transparent", "currentcolor",
];

/// Familias genéricas de fuente: nombrar solo la genérica no elige una fuente concreta.
const GENERICAS: &[&str] = &[
    "serif", "sans-serif", "monospace", "cursive", "fantasy", "system-ui", "ui-serif",
    "ui-sans-serif", "ui-monospace", "ui-rounded", "emoji", "math", "fangsong",
];

/// Color literal: hex o función de color. El nombre de color a secas solo cuenta en las directas.
static HEX: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"#[0-9a-fA-F]{3,8}\b"));
static FUNCION_COLOR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)\b(rgba?|hsla?|oklch|oklab|lch|lab|color|color-mix)\s*\(")
});

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    if !indice.hay_tokens() { return Vec::new(); }
    let permitidos: BTreeSet<&str> = PERMITIDOS.iter().copied().collect();
    let mut salida: Vec<Hallazgo> = indice.valores.iter()
        .filter(|v| es_deuda(v, &permitidos))
        .filter(|v| !indice.suprimida(&v.ruta, "css-valor-hardcoded", v.linea))
        .map(|v| Hallazgo::nuevo("css-valor-hardcoded", &v.ruta, v.linea,
            format!("`{}: {}` literal; el proyecto tiene tokens", v.propiedad, v.valor)))
        .collect();
    salida.extend(indice.arbitrarios.iter()
        .filter(|v| es_color_arbitrario(v))
        .filter(|v| !indice.suprimida(&v.ruta, "css-valor-hardcoded", v.linea))
        .map(|v| Hallazgo::nuevo("css-valor-hardcoded", &v.ruta, v.linea,
            format!("clase arbitraria `{}-[{}]` literal; el proyecto tiene tokens", v.propiedad, v.valor))));
    salida
}

/// ¿La declaración decide un valor a mano habiendo tokens con qué compararlo?
fn es_deuda(v: &Valor, permitidos: &BTreeSet<&str>) -> bool {
    let prop = v.propiedad.as_str();
    let valor = v.valor.as_str();
    // El color literal manda incluso si el valor mezcla un token: el literal es la decisión.
    if CON_COLOR.contains(&prop) && tiene_color_literal(valor) { return true; }
    if DIRECTAS.contains(&prop) { return !es_permitido(valor, permitidos); }
    if prop == "font-family" {
        return !valor.contains("var(") && !es_permitido(valor, permitidos) && !solo_genericas(valor);
    }
    if prop == "border-radius" {
        return !valor.contains("var(") && !es_permitido(valor, permitidos);
    }
    false
}

/// ¿El valor lleva un color escrito a mano (hex o función de color)?
fn tiene_color_literal(valor: &str) -> bool {
    HEX.as_ref().is_some_and(|r| r.is_match(valor))
        || FUNCION_COLOR.as_ref().is_some_and(|r| r.is_match(valor))
}

/// ¿La clase arbitraria lleva un color literal sin token de por medio?
/// `bg-[color-mix(in_oklch,var(--x)_5%)]` y `shadow-[0_0_0_1px_hsl(var(--x))]` usan token: no se marcan.
fn es_color_arbitrario(v: &Valor) -> bool {
    !v.valor.contains("var(") && tiene_color_literal(&v.valor)
}

/// ¿El valor ya usa un token, es una palabra clave neutra o está en la lista blanca?
fn es_permitido(valor: &str, permitidos: &BTreeSet<&str>) -> bool {
    valor.contains("var(")
        || permitidos.contains(valor)
        || valor.split_whitespace().all(|t| permitidos.contains(t.trim_end_matches(',')))
}

/// ¿Todos los nombres de la familia son genéricos (o neutros)? `Arial, sans-serif` no lo es.
fn solo_genericas(valor: &str) -> bool {
    valor.split(',')
        .map(|t| t.trim().trim_matches(|c| c == '"' || c == '\'').to_ascii_lowercase())
        .all(|t| GENERICAS.contains(&t.as_str()) || PERMITIDOS.contains(&t.as_str()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn valor(propiedad: &str, valor: &str) -> Valor {
        Valor { ruta: "a.css".into(), linea: 1, propiedad: propiedad.into(), valor: valor.into() }
    }

    /// El color literal dentro de una abreviada o mezclado con un token es deuda; la abreviatura
    /// con token o sin color, no.
    #[test]
    fn el_literal_en_abreviadas_y_mixtos_salta() {
        let permitidos: BTreeSet<&str> = PERMITIDOS.iter().copied().collect();
        assert!(es_deuda(&valor("border", "1px solid #111"), &permitidos));
        assert!(es_deuda(&valor("box-shadow", "0 1px 2px rgba(0,0,0,0.3)"), &permitidos));
        assert!(es_deuda(&valor("background", "linear-gradient(var(--a), #fff)"), &permitidos));
        assert!(es_deuda(&valor("outline", "2px solid oklch(0.5 0 0)"), &permitidos));
        assert!(!es_deuda(&valor("border", "1px solid var(--suave)"), &permitidos));
        assert!(!es_deuda(&valor("border", "1px solid"), &permitidos));
        assert!(!es_deuda(&valor("box-shadow", "none"), &permitidos));
        assert!(!es_deuda(&valor("box-shadow", "var(--sombra)"), &permitidos));
    }

    /// `font-family` y `border-radius` literales saltan; el token, lo neutro y la genérica, no.
    #[test]
    fn familia_y_radio_literales_saltan() {
        let permitidos: BTreeSet<&str> = PERMITIDOS.iter().copied().collect();
        assert!(es_deuda(&valor("font-family", "arial, sans-serif"), &permitidos));
        assert!(es_deuda(&valor("border-radius", "8px"), &permitidos));
        assert!(!es_deuda(&valor("font-family", "var(--fuente), sans-serif"), &permitidos));
        assert!(!es_deuda(&valor("font-family", "sans-serif"), &permitidos));
        assert!(!es_deuda(&valor("border-radius", "50%"), &permitidos));
        assert!(!es_deuda(&valor("border-radius", "0"), &permitidos));
        assert!(!es_deuda(&valor("border-radius", "calc(var(--radio) * 1.5)"), &permitidos));
    }

    /// La clase arbitraria de color sin token salta; con `var(` dentro, no.
    #[test]
    fn la_arbitraria_de_color_salta() {
        assert!(es_color_arbitrario(&valor("bg", "#050200")));
        assert!(es_color_arbitrario(&valor("text", "#e8e7e3")));
        assert!(!es_color_arbitrario(&valor("bg", "color-mix(in oklch,var(--secondary) 5%)")));
        assert!(!es_color_arbitrario(&valor("text", "10px")));
        assert!(!es_color_arbitrario(&valor("ring", "3px")));
    }
}