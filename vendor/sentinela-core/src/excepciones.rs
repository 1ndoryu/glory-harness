/*! Excepciones locales declaradas en `sentinela.toml` de la raíz del repo.

[por que existe] La deuda heredada no se arregla el día que se enciende el gate, y silenciarla con
un comentario en cada línea la esconde del diff del dueño. Una excepción vive en un archivo único,
con motivo, dueño y caducidad, y se revisa de una vez.

[por que se rechaza en vez de aceptarse en silencio] Una excepción mal escrita que se ignora sin
avisar es peor que no tenerla: el agente cree que calló la deuda y el gate sigue rojo, o al revés.
Cada entrada inválida produce un aviso con el motivo del rechazo.

[por que no se puede callar la seguridad] Un `secreto-hardcodeado` o un `sql-interpolado` callado
por archivo sobrevive a la revisión. Esas reglas no admiten excepción: se corrigen. */

use std::path::Path;

use serde::Deserialize;

use crate::hallazgo::Hallazgo;
use crate::reglas;

/// Nombre del archivo que se busca en la raíz analizada.
pub const ARCHIVO: &str = "sentinela.toml";

/// Motivo mínimo de una excepción. «ok» o «temporal» no son un motivo.
pub const MOTIVO_MINIMO: usize = 15;

/// SG-122 (P0-6): absolutas de linea: ni `sentinela-ok` ni las marcas legacy las callan
/// (`apoyo::suprimida`). Distinta de `SEGURIDAD` (excepciones de `.toml`, mas estricta:
/// tambien `sql-interpolado` y `shell-interpolado`, que en linea si admiten motivo auditado).
pub const ABSOLUTAS: &[&str] = &[
    "secreto-hardcodeado", "secreto-en-log", "eval-en-codigo",
    "html-sin-sanitizar", "mime-type-cliente", "permisos-inseguros-shell", "tauri-seguridad",
];

/// ¿La regla es absoluta en linea (SG-122)? Acepta el sufijo `-rs`.
pub fn es_absoluta(regla: &str) -> bool {
    ABSOLUTAS.contains(&regla.strip_suffix("-rs").unwrap_or(regla))
}

/// Reglas que nunca se callan por `.toml`, ni con motivo ni con dueño.
const SEGURIDAD: &[&str] = &[
    "secreto-hardcodeado", "secreto-en-log", "sql-interpolado", "shell-interpolado",
    "html-sin-sanitizar", "mime-type-cliente",
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default)]
    excepcion: Vec<Entrada>,
    /// Ajuste opcional de primitivas UI (SG-54): exclusiones acotadas, nunca obligatorio.
    #[serde(default)]
    ui: Option<ConfigUi>,
}

/// Sección `[ui]` opcional: rutas fuera de las reglas de primitivas y primitivas omitidas.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfigUi {
    #[serde(default)]
    pub excluir: Vec<String>,
    #[serde(default)]
    pub omitir_primitivas: Vec<String>,
}

/// Nombres de primitiva que `[ui]` puede omitir.
pub const PRIMITIVAS_UI: &[&str] = &[
    "boton", "dialogo", "selector", "entrada", "area-texto", "casilla", "tabla", "menu",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entrada {
    /// Ruta relativa con `/`; admite `*` (un segmento) y `**` (todo lo que cuelga).
    pub ruta: String,
    /// Obligatoria: una excepción que calla todas las reglas de un archivo es un agujero.
    pub regla: Option<String>,
    /// Obligatorio: por qué se acepta esta deuda.
    pub motivo: String,
    /// Obligatorio: quién la revisa cuando caduque.
    pub duenio: Option<String>,
    /// Obligatorio, `YYYY-MM-DD`: sin caducidad, la deuda es para siempre.
    pub hasta: Option<String>,
}

pub struct Excepciones {
    lista: Vec<Entrada>,
    /// Problemas de configuración: se imprimen y no se aplican.
    pub avisos: Vec<String>,
    /// Rutas excluidas de `ui-primitiva-*` por la sección `[ui]` (validadas).
    pub ui_excluir: Vec<String>,
    /// Primitivas omitidas por `[ui]` (validadas contra `PRIMITIVAS_UI`).
    pub ui_omitir: Vec<String>,
}

impl Excepciones {
    /// Carga `sentinela.toml` si existe; sin archivo, lista vacía.
    pub fn cargar(raiz: &Path) -> Self {
        let ruta = raiz.join(ARCHIVO);
        let texto = match std::fs::read_to_string(&ruta) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Self { lista: Vec::new(), avisos: Vec::new(), ui_excluir: Vec::new(), ui_omitir: Vec::new() };
            }
            Err(e) => {
                return Self { lista: Vec::new(), avisos: vec![format!("{ARCHIVO}: no se pudo leer: {e}")], ui_excluir: Vec::new(), ui_omitir: Vec::new() };
            }
        };
        match toml::from_str::<Config>(&texto) {
            Ok(c) => filtrar(c, &hoy()),
            Err(e) => Self { lista: Vec::new(), avisos: vec![format!("{ARCHIVO}: {e}")], ui_excluir: Vec::new(), ui_omitir: Vec::new() },
        }
    }

    pub fn llamadas(&self) -> usize {
        self.lista.len()
    }

    /// ¿El hallazgo cae en una excepción válida?
    pub fn cubre(&self, h: &Hallazgo) -> bool {
        self.lista.iter().any(|e| {
            e.regla.as_ref().is_some_and(|r| r.as_str() == h.regla) && coincide(&e.ruta, &h.ruta)
        })
    }

    /// Aplica las excepciones y devuelve cuántos hallazgos se callaron.
    pub fn aplicar(&self, hallazgos: &mut Vec<Hallazgo>) -> usize {
        let antes = hallazgos.len();
        hallazgos.retain(|h| !self.cubre(h));
        antes - hallazgos.len()
    }
}

/// Separa las entradas válidas de las rechazadas, con un aviso por cada rechazo.
fn filtrar(c: Config, hoy: &str) -> Excepciones {
    let mut avisos = Vec::new();
    let mut lista = Vec::new();
    for entrada in c.excepcion {
        match validar(&entrada, hoy) {
            Ok(()) => lista.push(entrada),
            Err(motivo) => avisos.push(format!("{ARCHIVO}: {} rechazada: {motivo}", entrada.ruta)),
        }
    }
    let (mut ui_excluir, mut ui_omitir) = (Vec::new(), Vec::new());
    if let Some(ui) = c.ui {
        for ruta in ui.excluir {
            match validar_ruta(&ruta) {
                Ok(()) => ui_excluir.push(ruta),
                Err(m) => avisos.push(format!("{ARCHIVO}: [ui] excluir rechazada: {m}")),
            }
        }
        for prim in ui.omitir_primitivas {
            if PRIMITIVAS_UI.contains(&prim.as_str()) { ui_omitir.push(prim); }
            else { avisos.push(format!("{ARCHIVO}: [ui] primitiva `{prim}` desconocida")); }
        }
    }
    Excepciones { lista, avisos, ui_excluir, ui_omitir }
}

/// Todas las reglas conocidas: `TODAS` más las de árbol.
fn regla_conocida(nombre: &str) -> bool {
    // md-largo (SG-14) y carpeta-agente (SG-193) viven en el diagnostico de protocolo, no en el motor de check.
    reglas::TODAS.iter().any(|r| r.nombre() == nombre) || reglas::DE_ARBOL.contains(&nombre) || matches!(nombre, "md-largo" | "carpeta-agente")
}

/// Rechaza lo que el plan prohíbe, con el motivo exacto del rechazo.
fn validar(e: &Entrada, hoy: &str) -> Result<(), String> {
    let Some(regla) = e.regla.as_deref() else {
        return Err("sin `regla`: una excepción no puede callar todas las reglas de un archivo".to_owned());
    };
    if regla.trim().is_empty() { return Err("`regla` vacía".to_owned()); }
    if !regla_conocida(regla) { return Err(format!("`{regla}` no es una regla del motor (¿error de tecleo?)")); }
    if SEGURIDAD.contains(&regla) {
        return Err(format!("`{regla}` es de seguridad: no admite excepción, se corrige"));
    }
    if e.motivo.trim().chars().count() < MOTIVO_MINIMO {
        return Err(format!("el motivo necesita {MOTIVO_MINIMO} caracteres o más"));
    }
    match &e.duenio {
        Some(d) if d.trim().chars().count() >= 3 => {}
        _ => return Err("sin `duenio`: nadie la revisará cuando caduque".to_owned()),
    }
    match &e.hasta {
        None => return Err("sin `hasta`: una excepción sin caducidad es deuda para siempre".to_owned()),
        Some(fecha) => validar_fecha(fecha, hoy)?,
    }
    validar_ruta(&e.ruta)
}

/// Ruta relativa, sin `..`, sin absolutas y con comodines acotados.
fn validar_ruta(ruta: &str) -> Result<(), String> {
    let r = ruta.trim();
    if r.is_empty() { return Err("`ruta` vacía".to_owned()); }
    if r.starts_with('/') || r.contains('\\') { return Err(format!("`{r}`: usa una ruta relativa con `/`")); }
    let segmentos: Vec<&str> = r.split('/').collect();
    if segmentos.contains(&"..") { return Err(format!("`{r}`: `..` no vale")); }
    if matches!(segmentos.first(), Some(&"*") | Some(&"**")) {
        return Err(format!("`{r}`: empieza por comodín y callaría el árbol entero"));
    }
    for (i, s) in segmentos.iter().enumerate() {
        // `**` entero es el comodín total y vale solo como último segmento: se reconoce
        // antes del conteo, que si no lo rechazaba siempre (bug destapado por SG-54).
        if *s == "**" {
            if i + 1 != segmentos.len() {
                return Err(format!("`{r}`: `**` solo puede ser el último segmento"));
            }
            continue;
        }
        // `*` o un sufijo como `*.rs`: dos formas, y solo una por segmento.
        if s.matches('*').count() > 1 {
            return Err(format!("`{r}`: un solo comodín por segmento"));
        }
        if s.contains('*') && i == 0 {
            return Err(format!("`{r}`: el primer segmento no puede ser comodín (callaría todo)"));
        }
        if s.contains('*') && *s != "*" && *s != "**" && !s.starts_with('*') && !s.ends_with('*') {
            return Err(format!("`{r}`: el comodín va al principio o al final del segmento"));
        }
    }
    Ok(())
}

/// Fecha `YYYY-MM-DD` válida y no pasada.
fn validar_fecha(fecha: &str, hoy: &str) -> Result<(), String> {
    let (a, m, d) = parsear(fecha).ok_or_else(|| format!("`{fecha}` no es una fecha YYYY-MM-DD"))?;
    let (ha, hm, hd) = parsear(hoy).ok_or_else(|| "no se pudo leer la fecha de hoy".to_owned())?;
    if (a, m, d) < (ha, hm, hd) {
        return Err(format!("caducó el {fecha}: quítala o renuévala con un motivo"));
    }
    Ok(())
}

fn parsear(fecha: &str) -> Option<(i32, u32, u32)> {
    let mut partes = fecha.trim().split('-');
    let a: i32 = partes.next()?.parse().ok()?;
    let m: u32 = partes.next()?.parse().ok()?;
    let d: u32 = partes.next()?.parse().ok()?;
    if partes.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) { return None; }
    Some((a, m, d))
}

/// Fecha de hoy en UTC, `YYYY-MM-DD`, sin depender de un crate de fechas.
pub fn hoy() -> String {
    let dias = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    let (a, m, d) = civil(dias);
    format!("{a:04}-{m:02}-{d:02}")
}

/// Días desde 1970-01-01 a fecha civil (algoritmo de Howard Hinnant).
fn civil(dias: i64) -> (i64, u32, u32) {
    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Coincide por segmentos: `*` uno, `**` el resto, `*.rs` por sufijo, y `dir/` todo lo que cuelga.
pub fn coincide(patron: &str, ruta: &str) -> bool {
    let mut partes: Vec<&str> = patron.split('/').filter(|s| !s.is_empty()).collect();
    if patron.ends_with('/') { partes.push("**"); }
    let r: Vec<&str> = ruta.split('/').filter(|s| !s.is_empty()).collect();
    coincide_segmentos(&partes, &r)
}

fn coincide_segmentos(p: &[&str], r: &[&str]) -> bool {
    match p.first() {
        None => r.is_empty(),
        Some(&"**") => true,
        Some(seg) => {
            let Some(actual) = r.first() else { return false };
            if !segmento(seg, actual) { return false; }
            coincide_segmentos(&p[1..], &r[1..])
        }
    }
}

/// ¿El segmento del patrón coincide con el de la ruta? `*`, `*.ext`, `pre*` o igualdad.
fn segmento(patron: &str, ruta: &str) -> bool {
    if patron == "*" { return true; }
    match (patron.strip_prefix('*'), patron.strip_suffix('*')) {
        (Some(sufijo), _) if !sufijo.is_empty() => ruta.ends_with(sufijo),
        (_, Some(prefijo)) if !prefijo.is_empty() => ruta.starts_with(prefijo),
        _ => patron == ruta,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn h(regla: &'static str, ruta: &str) -> Hallazgo {
        Hallazgo::nuevo(regla, ruta, 1, "x")
    }

    fn cargar(texto: &str) -> Option<Excepciones> {
        let dir = std::env::temp_dir().join(format!("sentinela-exc-{}-{}", std::process::id(), texto.len()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok()?;
        std::fs::write(dir.join(ARCHIVO), texto).ok()?;
        let cargadas = Excepciones::cargar(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        Some(cargadas)
    }

    #[test]
    fn una_excepcion_completa_cubre_su_regla_y_no_otra() {
        let e = cargar(
            "[[excepcion]]\nruta = \"a/b.rs\"\nregla = \"funcion-larga\"\n\
             motivo = \"el parser viejo se reescribe en S9\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n",
        );
        let Some(e) = e else { return };
        assert!(e.avisos.is_empty(), "{:?}", e.avisos);
        assert!(e.cubre(&h("funcion-larga", "a/b.rs")));
        assert!(!e.cubre(&h("archivo-enorme", "a/b.rs")));
    }

    /// Una ruta con comodín total al final acota una carpeta entera: el conteo de comodines
    /// rechazaba ese segmento antes de reconocerlo y toda excepción de carpeta caía (bug SG-54).
    #[test]
    fn la_ruta_con_doble_comodin_final_es_valida() {
        let e = cargar(
            "[[excepcion]]\nruta = \"interfaz/src/editor/**\"\nregla = \"ui-primitiva-cruda\"\n\
             motivo = \"herramienta interna de editor visual sin sistema\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n",
        );
        let Some(e) = e else { return };
        assert!(e.avisos.is_empty(), "{:?}", e.avisos);
        assert!(e.cubre(&h("ui-primitiva-cruda", "interfaz/src/editor/panel/x.tsx")));
        assert!(!e.cubre(&h("ui-primitiva-cruda", "interfaz/src/otra/x.tsx")));
    }
    #[test]
    fn lo_invalido_se_rechaza_con_aviso() {
        let casos = [
            ("[[excepcion]]\nruta = \"a.rs\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "sin regla"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"funcion-larga\"\nmotivo = \"ok\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "motivo corto"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nhasta = \"2099-01-01\"\n", "sin dueño"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\n", "sin caducidad"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2001-01-01\"\n", "caducada"),
            ("[[excepcion]]\nruta = \"../fuera.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "ruta con .."),
            ("[[excepcion]]\nruta = \"**\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "comodín total"),
            ("[[excepcion]]\nruta = \"*/x.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "comodín inicial"),
            ("[[excepcion]]\nruta = \"a/**/b.rs\"\nregla = \"funcion-larga\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "comodín intermedio"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"sql-interpolado\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "regla de seguridad"),
            ("[[excepcion]]\nruta = \"a.rs\"\nregla = \"no-existe\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n", "regla desconocida"),
        ];
        for (texto, caso) in casos {
            let Some(e) = cargar(texto) else { continue };
            assert_eq!(e.avisos.len(), 1, "{caso}: {:?}", e.avisos);
            assert_eq!(e.llamadas(), 0, "{caso}: una entrada inválida no debe aplicarse");
        }
    }

    #[test]
    fn los_comodines_acotados_coinciden() {
        assert!(coincide("src/*.rs", "src/a.rs"));
        assert!(!coincide("src/*.rs", "src/a/b.rs"));
        assert!(coincide("src/**", "src/a/b.rs"));
        assert!(coincide("legado/", "legado/"));
        assert!(!coincide("legado/", "legado.rs"));
    }
}
