/*! `css-especificacion-diseno-local`: una clase interactiva local recrea una receta visual.

[por que existe] Un menú, desplegable o trigger puede llamarse `lowan-context-menu__item`,
`mi-dropdown__opcion` o `menuContextualItem` y redefinir a mano fondo, borde, tipografía, padding y
estados hover. Esa receta local duplica o pisa el sistema de diseño compartido (el menú contextual
del OS, por ejemplo) y se desincroniza al primer rediseño. La regla recupera la detección genérica
de Sentinel sin listas de clases de un proyecto.

[por que raíz + rol + cursor + dos propiedades] No basta `item` ni `panel`: una hoja de
componente legítima pinta su propia fila (`.icon-editor-item`, `.notificacionesPopover__item`,
`.desktop-app-toolbar__item`, `.sidebar-tema-opcion`) con padding y borde. La señal fuerte de una
receta de componente compartido reapropiada es que el nombre declare la raíz del componente
(`menu`, `submenu`, `dropdown`, `desplegable`, `trigger`, `contextmenu`) y un rol de elemento
(`item`, `opcion`, `option`, `trigger`, `menu`, `submenu`, `dropdown`, `desplegable`, `panel`,
`lista`) —camelCase o kebab—, además de `cursor: pointer` y al menos dos propiedades visuales de
receta. Solo layout (display, gap, grid) no salta.

[por que excluye archivos receta] `variables.css`, `reset.css`, `button.css`, `modal.css`,
`contextmenu.css`, `desktop-context-menu.css` y `desktop-menu.css` son las hojas canónicas donde
la receta vive por definición. Un proyecto que quiere una receta propia la centraliza ahí o usa
las clases del sistema; `sentinela-ok` y `sentinel-disable-file` (sintaxis legacy que el índice
ya respeta) callan una excepción motivada. */

use std::collections::BTreeSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::reglas::apoyo;
use crate::reglas::css::indice::{BloqueCss, Indice};

pub const REGLA: &str = "css-especificacion-diseno-local";

/// Hojas canónicas del sistema: aquí una receta de componente sí puede vivir.
const ARCHIVOS_RECETA: &[&str] = &[
    "button.css", "contextmenu.css", "desktop-context-menu.css", "desktop-menu.css", "modal.css",
    "reset.css", "init.css", "variables.css",
];

/// Raíz de componente compartido: nombra el menú/desplegable al que pertenece la clase.
const RAICES_COMPONENTE: &[&str] = &[
    "menu", "submenu", "dropdown", "desplegable", "trigger", "contextmenu",
];

/// Rol de elemento interactivo dentro del componente.
const ROLES_ELEMENTO: &[&str] = &[
    "item", "opcion", "option", "trigger", "menu", "submenu", "dropdown", "desplegable", "panel",
    "lista",
];

static CLASE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.([A-Za-z_][A-Za-z0-9_-]*)")
});
static CURSOR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?i)(?:^|[;\s])cursor\s*:\s*pointer\b")
});
static PROPIEDAD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(
        r"(?i)(?:^|[;\s])(background(?:-color|-image)?|border(?:-(?:top|right|bottom|left|color|style|width))?|border-radius|box-shadow|color|font-size|font-family|font-weight|line-height|letter-spacing|padding(?:-(?:top|right|bottom|left))?|text-align|text-decoration|transition|animation|opacity)\s*:",
    )
});

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    for bloque in &indice.bloques {
        if es_hoja_receta(&bloque.ruta) || indice.suprimida(&bloque.ruta, REGLA, bloque.linea) {
            continue;
        }
        let Some((clase, props)) = receta_local(bloque) else { continue };
        salida.push(Hallazgo::nuevo(
            REGLA,
            &bloque.ruta,
            bloque.linea,
            format!(
                "la clase `.{clase}` define una receta visual local ({}); reutiliza la clase canónica del sistema y deja aquí solo layout",
                props.join(", ")
            ),
        ));
    }
    salida
}

/// Clase con rol interactivo y propiedades de receta del bloque, si es una especificación local.
fn receta_local(bloque: &BloqueCss) -> Option<(String, Vec<String>)> {
    if !CURSOR.as_ref().is_some_and(|r| r.is_match(&bloque.cuerpo)) { return None; }
    let clases = CLASE.as_ref()?;
    let clase = clases.captures_iter(&bloque.selector)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .find(|nombre| tiene_rol_interactivo(nombre))?;
    let props = propiedades_diseno(&bloque.cuerpo);
    (props.len() >= 2).then(|| (clase.to_owned(), props))
}

/// ¿El nombre declara el componente (menú/desplegable/trigger) y un rol de elemento interactivo?
fn tiene_rol_interactivo(nombre: &str) -> bool {
    let tokens = tokens_de(nombre);
    let tiene_raiz = tokens.iter().any(|t| RAICES_COMPONENTE.contains(&t.as_str()));
    let ultimo = tokens.last().map(String::as_str).unwrap_or("");
    tiene_raiz && ROLES_ELEMENTO.contains(&ultimo)
}

/// Trocea camelCase y separadores kebab/snake en tokens en minúsculas.
fn tokens_de(nombre: &str) -> Vec<String> {
    let mut con_espacios = String::with_capacity(nombre.len() + 4);
    let mut previo_minuscula = false;
    for ch in nombre.chars() {
        if ch.is_ascii_uppercase() && previo_minuscula { con_espacios.push(' '); }
        con_espacios.push(ch);
        previo_minuscula = ch.is_ascii_lowercase() || ch.is_ascii_digit();
    }
    con_espacios.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Familias de propiedades de receta presentes en el cuerpo, sin repetir.
fn propiedades_diseno(cuerpo: &str) -> Vec<String> {
    let Some(re) = PROPIEDAD.as_ref() else { return Vec::new() };
    let mut vistas: BTreeSet<String> = BTreeSet::new();
    for c in re.captures_iter(cuerpo) {
        let Some(prop) = c.get(1) else { continue };
        vistas.insert(familia(prop.as_str()));
    }
    vistas.into_iter().collect()
}

/// Agrupa sufijos de la misma familia (`border-top` y `border` cuentan como una).
fn familia(prop: &str) -> String {
    let p = prop.to_ascii_lowercase();
    if p.starts_with("background") { return "background".into(); }
    if p.starts_with("border-radius") { return "border-radius".into(); }
    if p.starts_with("border") { return "border".into(); }
    if p.starts_with("padding") { return "padding".into(); }
    p
}

/// ¿La ruta es una hoja receta canónica donde la especificación de diseño sí vive?
fn es_hoja_receta(ruta: &str) -> bool {
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta).to_ascii_lowercase();
    ARCHIVOS_RECETA.contains(&nombre.as_str())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn bloque(selector: &str, cuerpo: &str) -> BloqueCss {
        BloqueCss { ruta: "app/panel.css".into(), linea: 1, selector: selector.into(), cuerpo: cuerpo.into() }
    }

    /// Un item de menú con receta visual local salta; el layout suelto o sin cursor no.
    #[test]
    fn el_item_con_receta_local_salta() {
        let con_receta = bloque(".mi-menu__item", "padding: 4px 8px; background: red; color: white; cursor: pointer;");
        assert!(receta_local(&con_receta).is_some());
        let camel = bloque(".menuContextualItem", "padding: 4px 8px; background: red; color: white; cursor: pointer;");
        assert!(receta_local(&camel).is_some());
        let solo_layout = bloque(".mi-menu__item", "display: flex; gap: 4px; cursor: pointer;");
        assert!(receta_local(&solo_layout).is_none());
        let sin_rol = bloque(".panel-titulo", "padding: 4px 8px; background: red; color: white; cursor: pointer;");
        assert!(receta_local(&sin_rol).is_none());
    }

    /// Filas locales de hojas de componente legítimas no saltan; una hoja receta calla.
    #[test]
    fn las_filas_locales_y_la_hoja_receta_callan() {
        let cuerpo = "padding: 4px 8px; border: 1px solid var(--borde); cursor: pointer;";
        for selector in [".icon-editor-item", ".notificacionesPopover__item", ".sidebar-tema-opcion", ".desktop-app-toolbar__item"] {
            assert!(receta_local(&bloque(selector, cuerpo)).is_none(), "{selector} no debería saltar");
        }
        assert!(es_hoja_receta("interfaz/src/styles/variables.css"));
        assert!(es_hoja_receta("frontend/src/styles/desktop/desktop-context-menu.css"));
        assert!(!es_hoja_receta("interfaz/src/ui/panel.css"));
    }
}
