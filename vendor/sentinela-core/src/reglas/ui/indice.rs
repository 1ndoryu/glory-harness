/*! Índice de primitivas UI por archivo: usos crudos, envoltorios y dueño exportado.

[por que autodescubierto y no declarado] Ningún proyecto mantiene un contrato de componentes:
se infiere de las señales estándar (etiquetas y roles W3C, imports de librerías de primitivas,
`data-slot` y `ComponentProps<"button">`) quién envuelve ya cada primitiva. Nombre y ruta del
dueño salen del propio árbol, nunca de una tabla en Rust.

[por que solo .tsx/.jsx aquí] La señal cruda de este índice es JSX: un `<button>` dentro de una
cadena de un `.ts` de utilidades no es un control. En `.ts` vanilla los controles nacen de
fábricas DOM (`createEl`/`createElement`) y los lee `fabricas.rs` con el mismo contrato. Los
archivos de prueba quedan fuera en `extraer`.

[por que dos marcas de dueño, calibrado con medición real] Envuelve una librería de
primitivas (Radix, Base UI, Headless UI, `data-slot`, `ComponentProps`) o devuelve la
primitiva como elemento raíz en carpeta de componentes (`ui/`, `componentes/`, `components/`).
Renderizarla anidada dentro de otro elemento es detalle interno de un compuesto (el botón de
cierre de un modal), no implementación de la primitiva: no cuenta como dueño ni como crudo. */

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::reglas::apoyo;
use crate::vista::Vista;

/// Las 8 primitivas estándar vigiladas, siempre exigidas (SG-54).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Primitiva {
    Boton,
    Dialogo,
    Selector,
    Entrada,
    AreaTexto,
    Casilla,
    Tabla,
    Menu,
}

impl Primitiva {
    pub fn nombre(self) -> &'static str {
        match self {
            Primitiva::Boton => "boton",
            Primitiva::Dialogo => "dialogo",
            Primitiva::Selector => "selector",
            Primitiva::Entrada => "entrada",
            Primitiva::AreaTexto => "area-texto",
            Primitiva::Casilla => "casilla",
            Primitiva::Tabla => "tabla",
            Primitiva::Menu => "menu",
        }
    }

    /// Señal cruda mínima para el mensaje cuando aún no hay dueño que citar.
    pub fn cruda(self) -> &'static str {
        match self {
            Primitiva::Boton => "<button>",
            Primitiva::Dialogo => "role=\"dialog\"",
            Primitiva::Selector => "<select>",
            Primitiva::Entrada => "<input>",
            Primitiva::AreaTexto => "<textarea>",
            Primitiva::Casilla => "<input type=\"checkbox\">",
            Primitiva::Tabla => "<table>",
            Primitiva::Menu => "role=\"menu\"",
        }
    }
}

/// Un uso crudo de una primitiva en un archivo, con su línea y su señal tal cual apareció.
#[derive(Debug, Clone)]
pub struct UsoCrudo {
    pub primitiva: Primitiva,
    pub linea: usize,
    pub senal: String,
}

/// Lo que un archivo .tsx/.jsx aporta al índice UI.
#[derive(Debug, Clone)]
pub struct ArchivoUi {
    /// Ruta (relativa al proyecto, o de presentación si viene de una base hermana).
    pub ruta: String,
    /// Nombre del componente exportado, o el del archivo si no se pudo leer.
    pub exporta: String,
    /// ¿Vive en carpeta de componentes reutilizables (`ui/`, `componentes/`, `components/`)?
    pub en_componentes: bool,
    /// Usos crudos de etiquetas/roles estándar.
    pub crudos: Vec<UsoCrudo>,
    /// Primitiva -> primera línea que la envuelve (librería, `data-slot`, `ComponentProps`
    /// o el propio render de la señal cruda).
    pub dueno_lineas: BTreeMap<Primitiva, usize>,
    /// Envoltorios fuertes: import de librería de primitivas, `data-slot`, `ComponentProps`.
    /// [por que dos marcas] Medido en el taller (SG-54): todo componente compuesto renderiza
    /// botones internos (el cierre del Modal, la barra de ventana); contar eso como dueño
    /// daba 11-16 dueños por primitiva. Dueño es quien envuelve librería o devuelve la
    /// primitiva como elemento raíz (`raiz_lineas`); el render anidado es interno, no dueño.
    pub fuertes: BTreeMap<Primitiva, usize>,
    /// Primitivas cuyo elemento raíz devuelve el componente (solo en carpeta de componentes).
    pub raiz_lineas: BTreeMap<Primitiva, usize>,
    /// Etiquetas capitalizadas usadas en el archivo (`<Boton>`, `<Modal>`): para contar
    /// cuántas pantallas usan cada componente y desempatar dueños (el genérico se usa,
    /// el específico de dominio apenas). Solo nombres de etiqueta, sin rutas.
    pub etiquetas: BTreeSet<String>,
}

impl ArchivoUi {
    /// ¿Este archivo implementa (y por tanto puede ser dueño de) la primitiva?
    ///
    /// La carpeta ya se exigió al anotar la raíz; el envoltorio fuerte vale en cualquier carpeta.
    pub fn es_dueno_de(&self, primitiva: Primitiva) -> bool {
        self.dueno_lineas.contains_key(&primitiva)
    }

    /// Nivel de la señal de dueño: 0 = envoltorio fuerte, 1 = elemento raíz.
    pub fn nivel_dueno(&self, primitiva: Primitiva) -> u8 {
        if self.fuertes.contains_key(&primitiva) { 0 } else { 1 }
    }
}

static ETIQUETA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"<(button|select|textarea|table|dialog)\b")
});
static ENTRADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?s)<input\b[^>]*>")
});
static TIPO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"type\s*=\s*(?:\{\s*)?["']([^"']+)["']"#)
});
static ROL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"role\s*=\s*(?:\{\s*)?["'](dialog|alertdialog|listbox|switch|checkbox|radio|menu|menubar)["']"#)
});
static MODAL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"aria-modal\s*=\s*(?:\{\s*)?["']?true"#)
});
static SLOT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"data-slot\s*=\s*(?:\{\s*)?["']([a-z-]+)["']"#)
});
static COMPONENT_PROPS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"ComponentProps(?:WithoutRef)?\s*<\s*["'](button|input|textarea|select|table)["']"#)
});
static IMPORT_NOMBRADO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?s)import\s+(?:type\s+)?\{([^}]+)\}\s+from\s+["']([^"']+)["']"#)
});
static IMPORT_RUTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?:from\s+|import\s+)["']([^"']+)["']"#)
});
/// Apertura de elemento cualquiera tras la raíz (para el velo que envuelve a un diálogo).
static APERTURA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"<([a-zA-Z][\w.]*)((?:\s[^>]*)?)>")
});
/// Elemento raíz que devuelve un componente: el primer tag tras `return (` o `=> (`.
static RAIZ: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?s)(?:return\s*\(?\s*|=>\s*\(?\s*)<([a-zA-Z][\w.]*)((?:\s[^>]*)?)>")
});
/// Etiqueta JSX capitalizada en uso (`<Boton>`, `<Dialogo.Foo>`): su primer segmento.
static ETIQUETA_USADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"<([A-Z][\w$]*)")
});
static EXPORTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"export\s+(?:default\s+)?(?:function\s+|class\s+|const\s+|let\s+|var\s+)([A-Za-z_$][\w$]*)")
});
static EXPORTA_LISTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"export\s*\{([^}]+)\}")
});

const CARPETAS_COMPONENTES: &[&str] = &["ui", "componentes", "components"];
const EXCLUIDOS_ENTRADA: &[&str] = &["hidden", "file", "range", "color"];
const DE_TEST: &[&str] = &["tests", "test", "__tests__", "fixtures"];

/// Extrae los hechos UI de un archivo; `None` si no es .tsx/.jsx o es de prueba.
pub fn extraer(ruta: &str, vista: &Vista) -> Option<ArchivoUi> {
    if es_de_prueba(ruta) { return None; }
    // `con_cadenas`: los comentarios ya están en blanco y los valores (`role="dialog"`) viven.
    let texto = &vista.con_cadenas;
    let mut crudos: Vec<UsoCrudo> = Vec::new();
    let mut fuertes: BTreeMap<Primitiva, usize> = BTreeMap::new();
    let mut raiz_lineas: BTreeMap<Primitiva, usize> = BTreeMap::new();
    anotar_etiquetas(texto, vista, &mut crudos);
    anotar_entradas(texto, vista, &mut crudos);
    anotar_roles(texto, vista, &mut crudos);
    anotar_envoltorios(texto, vista, &mut fuertes);
    if en_componentes(ruta) { anotar_raices(texto, vista, &mut raiz_lineas); }
    let mut dueno_lineas = fuertes.clone();
    for (primitiva, linea) in &raiz_lineas {
        let entrada = dueno_lineas.entry(*primitiva).or_insert(*linea);
        *entrada = (*entrada).min(*linea);
    }
    crudos.sort_by(|a, b| (a.linea, a.primitiva, &a.senal).cmp(&(b.linea, b.primitiva, &b.senal)));
    crudos.dedup_by(|a, b| a.primitiva == b.primitiva && a.linea == b.linea && a.senal == b.senal);
    Some(ArchivoUi {
        ruta: ruta.to_owned(),
        exporta: nombre_exportado(texto).unwrap_or_else(|| nombre_de_archivo(ruta)),
        en_componentes: en_componentes(ruta),
        crudos,
        dueno_lineas,
        fuertes,
        raiz_lineas,
        etiquetas: etiquetas_usadas(texto),
    })
}

/// ¿El archivo es de prueba o fixture? Sus controles no son la interfaz del producto.
pub(super) fn es_de_prueba(ruta: &str) -> bool {
    ruta.rsplit('/').next().is_some_and(|n| n.contains(".test.") || n.contains(".spec."))
        || ruta.split('/').any(|seg| DE_TEST.contains(&seg.to_ascii_lowercase().as_str()))
}

/// ¿Algún segmento es carpeta de componentes reutilizables?
pub fn en_componentes(ruta: &str) -> bool {
    ruta.split('/').any(|seg| CARPETAS_COMPONENTES.contains(&seg.to_ascii_lowercase().as_str()))
}

/// Etiquetas directamente vigiladas: button, select, textarea, table, dialog.
fn anotar_etiquetas(texto: &str, vista: &Vista, crudos: &mut Vec<UsoCrudo>) {
    let Some(re) = ETIQUETA.as_ref() else { return };
    for c in re.captures_iter(texto) {
        let (Some(tag), Some(total)) = (c.get(1), c.get(0)) else { continue };
        let primitiva = match tag.as_str() {
            "button" => Primitiva::Boton,
            "select" => Primitiva::Selector,
            "textarea" => Primitiva::AreaTexto,
            "table" => Primitiva::Tabla,
            _ => Primitiva::Dialogo,
        };
        let linea = vista.linea_de(total.start());
        crudos.push(UsoCrudo { primitiva, linea, senal: format!("<{}>", tag.as_str()) });
    }
}

/// `<input>` con su `type`: los excluidos no cuentan; checkbox/radio son `casilla`.
fn anotar_entradas(texto: &str, vista: &Vista, crudos: &mut Vec<UsoCrudo>) {
    let Some(re) = ENTRADA.as_ref() else { return };
    let tipo_re = TIPO.as_ref();
    for c in re.captures_iter(texto) {
        let Some(total) = c.get(0) else { continue };
        let tipo = tipo_re.and_then(|r| r.captures(total.as_str())).and_then(|t| t.get(1))
            .map_or("", |t| t.as_str());
        let linea = vista.linea_de(total.start());
        if EXCLUIDOS_ENTRADA.contains(&tipo) { continue; }
        let (primitiva, senal) = if matches!(tipo, "checkbox" | "radio") {
            (Primitiva::Casilla, format!("<input type=\"{tipo}\">"))
        } else {
            (Primitiva::Entrada, "<input>".to_owned())
        };
        crudos.push(UsoCrudo { primitiva, linea, senal });
    }
}

/// Roles ARIA de primitiva y `aria-modal`, que delata un diálogo sin role explícito.
fn anotar_roles(texto: &str, vista: &Vista, crudos: &mut Vec<UsoCrudo>) {
    if let Some(re) = ROL.as_ref() {
        for c in re.captures_iter(texto) {
            let (Some(rol), Some(total)) = (c.get(1), c.get(0)) else { continue };
            let primitiva = match rol.as_str() {
                "dialog" | "alertdialog" => Primitiva::Dialogo,
                "listbox" => Primitiva::Selector,
                "switch" | "checkbox" | "radio" => Primitiva::Casilla,
                _ => Primitiva::Menu,
            };
            crudos.push(UsoCrudo {
                primitiva,
                linea: vista.linea_de(total.start()),
                senal: format!("role=\"{}\"", rol.as_str()),
            });
        }
    }
    // `aria-modal="true"` en la misma línea que un role de diálogo es el mismo elemento: no duplica.
    let lineas_dialogo: std::collections::BTreeSet<usize> = crudos.iter()
        .filter(|u| u.primitiva == Primitiva::Dialogo).map(|u| u.linea).collect();
    if let Some(re) = MODAL.as_ref() {
        for c in re.captures_iter(texto) {
            let Some(total) = c.get(0) else { continue };
            let linea = vista.linea_de(total.start());
            if lineas_dialogo.contains(&linea) { continue; }
            crudos.push(UsoCrudo { primitiva: Primitiva::Dialogo, linea, senal: "aria-modal=\"true\"".to_owned() });
        }
    }
}

/// Elementos raíz que devuelve el componente: si la primitiva ES el elemento devuelto
/// (el `<button>` de Boton, el `<div role="dialog">` de Modal), el archivo la implementa.
/// Un botón anidado dentro de otro elemento es interno del compuesto, no su primitiva.
///
/// [por que el diálogo busca dos niveles] El patrón portal/velo envuelve el diálogo en un
/// elemento exterior (`<div role="presentation">` en Modal): la raíz inmediata no es diálogo
/// pero el primer anidado sí. Solo el diálogo extiende la búsqueda (dos aperturas), para no
/// volver a contar botones anidados de barras de ventana como dueños de botón.
fn anotar_raices(texto: &str, vista: &Vista, raiz_lineas: &mut BTreeMap<Primitiva, usize>) {
    let Some(re) = RAIZ.as_ref() else { return };
    let tipo_re = TIPO.as_ref();
    for c in re.captures_iter(texto) {
        let (Some(tag), Some(attrs), Some(total)) = (c.get(1), c.get(2), c.get(0)) else { continue };
        let mut primitiva = primitiva_de_raiz(tag.as_str(), attrs.as_str(), tipo_re);
        if primitiva.is_none() {
            primitiva = dialogo_anidado(texto, total.end(), tipo_re);
        }
        let Some(primitiva) = primitiva else { continue };
        let linea = vista.linea_de(total.start());
        let entrada = raiz_lineas.entry(primitiva).or_insert(linea);
        *entrada = (*entrada).min(linea);
    }
}

/// Diálogo en las dos aperturas siguientes a la raíz (velo/portal exterior), si lo hay.
fn dialogo_anidado(texto: &str, desde: usize, tipo_re: Option<&Regex>) -> Option<Primitiva> {
    let re = APERTURA.as_ref()?;
    for c in re.captures_iter(texto.get(desde..)?).take(2) {
        let (Some(tag), Some(attrs)) = (c.get(1), c.get(2)) else { continue };
        if primitiva_de_raiz(tag.as_str(), attrs.as_str(), tipo_re) == Some(Primitiva::Dialogo) {
            return Some(Primitiva::Dialogo);
        }
    }
    None
}

/// Primitiva de un elemento raíz según su etiqueta o su rol; ninguna si no lo es.
fn primitiva_de_raiz(tag: &str, attrs: &str, tipo_re: Option<&Regex>) -> Option<Primitiva> {
    match tag {
        "button" => return Some(Primitiva::Boton),
        "select" => return Some(Primitiva::Selector),
        "textarea" => return Some(Primitiva::AreaTexto),
        "table" => return Some(Primitiva::Tabla),
        "dialog" => return Some(Primitiva::Dialogo),
        "input" => {
            let tipo = tipo_re.and_then(|r| r.captures(attrs)).and_then(|t| t.get(1)).map_or("", |t| t.as_str());
            if EXCLUIDOS_ENTRADA.contains(&tipo) { return None; }
            return Some(if matches!(tipo, "checkbox" | "radio") { Primitiva::Casilla } else { Primitiva::Entrada });
        }
        _ => {}
    }
    if attrs.contains("aria-modal") && attrs.contains("true") { return Some(Primitiva::Dialogo); }
    for (rol, primitiva) in [
        ("dialog", Primitiva::Dialogo), ("alertdialog", Primitiva::Dialogo),
        ("listbox", Primitiva::Selector), ("switch", Primitiva::Casilla),
        ("checkbox", Primitiva::Casilla), ("radio", Primitiva::Casilla),
        ("menu", Primitiva::Menu), ("menubar", Primitiva::Menu),
    ] {
        if attrs.contains(&format!("\"{rol}\"")) || attrs.contains(&format!("'{rol}'")) {
            return Some(primitiva);
        }
    }
    None
}
/// Señales de que el archivo envuelve una librería de primitivas o declara el slot/tipo nativo.
fn anotar_envoltorios(texto: &str, vista: &Vista, dueno: &mut BTreeMap<Primitiva, usize>) {
    let marcar = |primitiva: Primitiva, offset: usize, dueno: &mut BTreeMap<Primitiva, usize>| {
        let linea = vista.linea_de(offset);
        let entrada = dueno.entry(primitiva).or_insert(linea);
        *entrada = (*entrada).min(linea);
    };
    if let Some(re) = IMPORT_RUTA.as_ref() {
        for c in re.captures_iter(texto) {
            let (Some(ruta), Some(total)) = (c.get(1), c.get(0)) else { continue };
            if let Some(primitiva) = primitiva_de_ruta(ruta.as_str()) {
                marcar(primitiva, total.start(), dueno);
            }
        }
    }
    if let Some(re) = IMPORT_NOMBRADO.as_ref() {
        for c in re.captures_iter(texto) {
            let (Some(nombres), Some(ruta)) = (c.get(1), c.get(2)) else { continue };
            if !ruta.as_str().contains("@headlessui/react") { continue; }
            let (_, Some(total)) = ((), c.get(0)) else { continue };
            for primitiva in primitivas_headless(nombres.as_str()) {
                marcar(primitiva, total.start(), dueno);
            }
        }
    }
    if let Some(re) = SLOT.as_ref() {
        for c in re.captures_iter(texto) {
            let (Some(slot), Some(total)) = (c.get(1), c.get(0)) else { continue };
            if let Some(primitiva) = primitiva_de_slot(slot.as_str()) {
                marcar(primitiva, total.start(), dueno);
            }
        }
    }
    if let Some(re) = COMPONENT_PROPS.as_ref() {
        for c in re.captures_iter(texto) {
            let (Some(tag), Some(total)) = (c.get(1), c.get(0)) else { continue };
            let primitiva = match tag.as_str() {
                "button" => Primitiva::Boton,
                "input" => Primitiva::Entrada,
                "textarea" => Primitiva::AreaTexto,
                "select" => Primitiva::Selector,
                _ => Primitiva::Tabla,
            };
            marcar(primitiva, total.start(), dueno);
        }
    }
}

/// Primitiva que una ruta de librería envuelve, o ninguna si no es de primitivas conocidas.
fn primitiva_de_ruta(ruta: &str) -> Option<Primitiva> {
    let es_libreria = ruta.contains("@radix-ui/") || ruta.contains("@base-ui/react/");
    if !es_libreria && !ruta.contains("@headlessui/react") { return None; }
    let ultimo = ruta.rsplit('/').next().unwrap_or(ruta);
    match ultimo {
        "button" => Some(Primitiva::Boton),
        "dialog" | "alert-dialog" => Some(Primitiva::Dialogo),
        "select" => Some(Primitiva::Selector),
        "checkbox" | "switch" | "radio-group" => Some(Primitiva::Casilla),
        "dropdown-menu" | "menu" | "menubar" => Some(Primitiva::Menu),
        "input" => Some(Primitiva::Entrada),
        "textarea" => Some(Primitiva::AreaTexto),
        "table" => Some(Primitiva::Tabla),
        _ => None,
    }
}

/// Nombres importados de Headless UI que envuelven una primitiva.
fn primitivas_headless(nombres: &str) -> Vec<Primitiva> {
    let mut salida = Vec::new();
    for nombre in nombres.split(',') {
        let nombre = nombre.split_whitespace().next().unwrap_or("");
        let primitiva = match nombre {
            "Dialog" => Some(Primitiva::Dialogo),
            "Menu" => Some(Primitiva::Menu),
            "Listbox" | "Combobox" => Some(Primitiva::Selector),
            "Switch" => Some(Primitiva::Casilla),
            _ => None,
        };
        if let Some(p) = primitiva { salida.push(p); }
    }
    salida
}

/// Primitiva que un `data-slot` declara (shadcn y derivados).
fn primitiva_de_slot(slot: &str) -> Option<Primitiva> {
    match slot {
        "button" => Some(Primitiva::Boton),
        "dialog" | "dialog-content" | "alert-dialog" => Some(Primitiva::Dialogo),
        "select" | "select-trigger" => Some(Primitiva::Selector),
        "input" => Some(Primitiva::Entrada),
        "textarea" => Some(Primitiva::AreaTexto),
        "switch" | "checkbox" | "radio-group-item" => Some(Primitiva::Casilla),
        "table" => Some(Primitiva::Tabla),
        "menu" | "dropdown-menu" | "dropdown-menu-content" => Some(Primitiva::Menu),
        _ => None,
    }
}

/// Etiquetas capitalizadas que el archivo renderiza, sin repetir.
fn etiquetas_usadas(texto: &str) -> BTreeSet<String> {
    let Some(re) = ETIQUETA_USADA.as_ref() else { return BTreeSet::new() };
    re.captures_iter(texto).filter_map(|c| c.get(1)).map(|n| n.as_str().to_owned()).collect()
}
/// Nombre del componente exportado por el archivo, si se puede leer.
pub(super) fn nombre_exportado(texto: &str) -> Option<String> {
    if let Some(re) = EXPORTA.as_ref() {
        if let Some(c) = re.captures(texto) {
            if let Some(n) = c.get(1) { return Some(n.as_str().to_owned()); }
        }
    }
    if let Some(re) = EXPORTA_LISTA.as_ref() {
        if let Some(c) = re.captures(texto) {
            if let Some(lista) = c.get(1) {
                let primero = lista.as_str().split(',').next().unwrap_or("").trim();
                let nombre = primero.rsplit(" as ").next().unwrap_or(primero).trim();
                if !nombre.is_empty() && nombre != "default" { return Some(nombre.to_owned()); }
            }
        }
    }
    None
}

/// Nombre de presentación cuando el archivo no exporta con nombre legible: el del archivo.
pub(super) fn nombre_de_archivo(ruta: &str) -> String {
    let nombre = ruta.rsplit('/').next().unwrap_or(ruta);
    let nombre = nombre.split('.').next().unwrap_or(nombre);
    if nombre.is_empty() { "componente".to_owned() } else { nombre.to_owned() }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    // Sin expect/unwrap (lint del workspace): si no extrae, el doble vacío hace fallar el assert.
    fn extrae(ruta: &str, fuente: &str) -> ArchivoUi {
        match extraer(ruta, &Vista::nueva(Lenguaje::Ts, fuente.to_owned())) {
            Some(a) => a,
            None => ArchivoUi {
                ruta: ruta.to_owned(), exporta: String::new(),
                en_componentes: en_componentes(ruta), crudos: Vec::new(),
                dueno_lineas: BTreeMap::new(), fuertes: BTreeMap::new(), raiz_lineas: BTreeMap::new(), etiquetas: BTreeSet::new(),
            },
        }
    }

    /// Las etiquetas y roles crudos se leen con línea; el comentario no cuenta.
    #[test]
    fn los_crudos_llevan_linea_y_el_comentario_no_cuenta() {
        let a = extrae("src/Pantalla.tsx",
            "// <button> comentado\nconst A = () => <button>x</button>;\nconst B = () => <input type=\"checkbox\" />;\n");
        let pares: Vec<(Primitiva, usize)> = a.crudos.iter().map(|u| (u.primitiva, u.linea)).collect();
        assert_eq!(pares, vec![(Primitiva::Boton, 2), (Primitiva::Casilla, 3)], "{pares:?}");
    }

    /// Un `<select>` JSX es selector crudo con su línea; no se confunde con otro control.
    #[test]
    fn el_select_jsx_es_selector_crudo() {
        let a = extrae("src/Pantalla.tsx",
            "const A = () => <select value={x}><option>a</option></select>;\n");
        let pares: Vec<(Primitiva, usize, &str)> = a.crudos.iter()
            .map(|u| (u.primitiva, u.linea, u.senal.as_str())).collect();
        assert_eq!(pares, vec![(Primitiva::Selector, 1, "<select>")], "{pares:?}");
    }

    /// `hidden`/`file`/`range`/`color` no son entrada de texto; `password` sí, y el tipo dinámico también.
    #[test]
    fn los_tipos_excluidos_no_son_entrada() {
        let a = extrae("src/Pantalla.tsx",
            "const A = () => <input type=\"hidden\" />;\nconst B = () => <input type=\"password\" />;\nconst C = () => <input type={tipo} />;\nconst D = () => <input type=\"file\" />;\n");
        let entradas: Vec<&str> = a.crudos.iter().filter(|u| u.primitiva == Primitiva::Entrada).map(|u| u.senal.as_str()).collect();
        assert_eq!(entradas.len(), 2, "{entradas:?}");
        assert!(a.crudos.iter().all(|u| u.primitiva != Primitiva::Casilla));
    }

    /// Un envoltorio de librería o un `data-slot` marca dueño sin renderizar la etiqueta.
    #[test]
    fn los_envoltorios_marcan_dueno() {
        let a = extrae("src/components/ui/button.tsx",
            "import { Button as Raiz } from \"@base-ui/react/button\";\nexport function Button() { return <Raiz data-slot=\"button\" />; }\n");
        assert!(a.es_dueno_de(Primitiva::Boton));
        assert_eq!(a.exporta, "Button");
        assert!(en_componentes("src/components/ui/button.tsx"));
        assert!(!en_componentes("src/Pantalla.tsx"));
    }

    /// La raíz manda: devolver el <button> en componentes/ es dueño; anidarlo en un <div>
    /// es interno de un compuesto (medido: sin esto salían 11-16 dueños por primitiva).
    #[test]
    fn la_raiz_es_dueno_y_lo_anidado_no() {
        let raiz = extrae("src/componentes/Boton.tsx",
            "export function Boton() { return <button type=\"button\">ok</button>; }\n");
        assert!(raiz.es_dueno_de(Primitiva::Boton), "{raiz:?}");
        let anidado = extrae("src/componentes/BarraVentana.tsx",
            "export function BarraVentana() { return <div><button type=\"button\">x</button></div>; }\n");
        assert!(!anidado.es_dueno_de(Primitiva::Boton), "{anidado:?}");
        assert_eq!(anidado.nivel_dueno(Primitiva::Boton), 1);
    }

    /// El diálogo con velo exterior (`role="presentation"`) sigue siendo dueño de diálogo:
    /// es el patrón portal del Modal compartido, medido en plugin-base (SG-54).
    #[test]
    fn el_dialogo_con_velo_es_dueno() {
        let modal = extrae("src/componentes/Modal.tsx",
            "export function Modal() {\n return (\n  <div role=\"presentation\">\n   <div role=\"dialog\" aria-modal=\"true\">\n    <button>x</button>\n   </div>\n  </div>\n );\n}\n");
        assert!(modal.es_dueno_de(Primitiva::Dialogo), "{modal:?}");
        assert!(!modal.es_dueno_de(Primitiva::Boton), "{modal:?}");
    }
    /// Los archivos de prueba no entran al índice.
    #[test]
    fn los_archivos_de_prueba_quedan_fuera() {
        let v = Vista::nueva(Lenguaje::Ts, "export const A = () => <button />;\n".into());
        assert!(extraer("src/Pantalla.test.tsx", &v).is_none());
        assert!(extraer("tests/fixtures/Pantalla.tsx", &v).is_none());
    }
}