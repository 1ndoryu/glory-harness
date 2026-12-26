/*! `tauri-seguridad`: configuración de Tauri que abre la aplicación más de lo debido.

[por que] Un `tauri.conf.json` con `csp: null` (o ausente), `withGlobalTauri: true` o IPC
remoto, y unas capabilities con `remote.urls`, `shell:allow-execute` o `fs:allow-*`,
convierten cualquier XSS o webview comprometida en ejecución local. La CSP estricta y las
capabilities por webview son la configuración segura por defecto. Es absoluta (SG-122). */

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::reglas::apoyo;

static CSP_NULA: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#""csp"\s*:\s*null"#));
static CON_CSP: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#""csp"\s*:"#));
static GLOBAL_TAURI: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#""withGlobalTauri"\s*:\s*true"#));
static IPC_PELIGROSO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#""dangerousRemoteDomainIpcAccess"\s*:\s*(true|\[)"#)
});
static ACTIVO: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#""(enable|assetProtocol)"\s*:\s*true"#));
static PERMISO_MALO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#""(shell:allow-execute|fs:allow-[a-z-]+)""#)
});

/// ¿La ruta es un config de Tauri que esta regla juzga?
fn es_config(rel: &str) -> bool {
    let nombre = rel.rsplit('/').next().unwrap_or(rel);
    nombre == "tauri.conf.json"
        || ((rel.contains("/capabilities/") || rel.starts_with("capabilities/")) && rel.ends_with(".json"))
}

fn normaliza(ruta: &str) -> String { ruta.replace('\\', "/") }

/// Hallazgos de `tauri-seguridad` sobre los configs del árbol (regla de árbol).
/// En parcial solo entran los configs de carpetas tocadas; en completa, todos los del disco.
pub fn hallazgos(raiz: &Path, rutas: &[String], completa: bool) -> Vec<Hallazgo> {
    let mut candidatos: Vec<(String, PathBuf)> = Vec::new();
    let mut vistos: Vec<PathBuf> = Vec::new();
    let mut anadir = |rel: String, abs: PathBuf| {
        if !vistos.contains(&abs) { vistos.push(abs.clone()); candidatos.push((rel, abs)); }
    };
    for ruta in rutas {
        let rel = normaliza(ruta);
        // sentinela-ok(path-join-sin-canonicalize): ruta relativa del alcance del propio proyecto
        if es_config(&rel) { anadir(rel.clone(), raiz.join(&rel)); }
    }
    let mut en_disco: Vec<(String, PathBuf)> = Vec::new();
    recolectar(raiz, raiz, &mut en_disco);
    for (rel, abs) in en_disco {
        // Parcial: solo si la carpeta del config (p. ej. src-tauri/) tiene algo tocado.
        let carpeta = rel.rsplit_once('/').map_or("", |(d, _)| d);
        let toca = completa || rutas.iter().any(|r| {
            let r = normaliza(r);
            r == rel || carpeta.is_empty() || r.starts_with(&format!("{carpeta}/"))
        });
        if toca { anadir(rel, abs); }
    }
    let mut salida = Vec::new();
    for (rel, abs) in candidatos {
        let Ok(texto) = std::fs::read_to_string(&abs) else { continue };
        if rel.ends_with("tauri.conf.json") {
            salida.extend(conf(&rel, &texto));
        } else {
            salida.extend(capabilities(&rel, &texto));
        }
    }
    salida
}

fn recolectar(raiz: &Path, dir: &Path, salida: &mut Vec<(String, PathBuf)>) {
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    for entrada in entradas.flatten() {
        let ruta = entrada.path();
        if ruta.is_dir() {
            if !crate::descubrir::es_tecnico(&ruta) { recolectar(raiz, &ruta, salida); }
        } else if let Ok(rel) = ruta.strip_prefix(raiz) {
            let rel = normaliza(&rel.to_string_lossy());
            if es_config(&rel) { salida.push((rel, ruta)); }
        }
    }
}

fn aviso(ruta: &str, linea: usize, mensaje: &str) -> Hallazgo {
    Hallazgo::nuevo("tauri-seguridad", ruta, linea, mensaje)
}

/// Claves duplicadas en el mismo objeto JSON (escaneo secuencial: cadenas, llaves y dos puntos).
fn claves_duplicadas(ruta: &str, lineas: &[&str]) -> Vec<Hallazgo> {
    let mut pila: Vec<Vec<String>> = vec![Vec::new()];
    let mut salida = Vec::new();
    for (i, linea) in lineas.iter().enumerate() {
        escanear_linea(linea, &mut pila, ruta, i + 1, &mut salida);
    }
    salida
}

/// Escanea una linea JSON: llaves mueven la pila de scopes y las cadenas-clave se registran.
fn escanear_linea(linea: &str, pila: &mut Vec<Vec<String>>, ruta: &str, ln: usize, salida: &mut Vec<Hallazgo>) {
    let chars: Vec<char> = linea.chars().collect();
    let mut j = 0usize;
    while j < chars.len() {
        match chars[j] {
            '{' => { pila.push(Vec::new()); j += 1; }
            '}' => { if pila.len() > 1 { pila.pop(); } j += 1; }
            '"' => {
                let nombre = leer_cadena_corta(&chars, &mut j);
                let mut k = j;
                while k < chars.len() && chars[k].is_whitespace() { k += 1; }
                registrar_si_clave(&chars, k, nombre, pila, ruta, ln, salida);
                j = k;
            }
            _ => j += 1,
        }
    }
}

/// Si tras la cadena hay `:`, es una clave del objeto actual: se registra y se avisa si duplica.
fn registrar_si_clave(chars: &[char], k: usize, nombre: String, pila: &mut [Vec<String>], ruta: &str, ln: usize, salida: &mut Vec<Hallazgo>) {
    if k >= chars.len() || chars[k] != ':' || nombre.is_empty() { return; }
    let Some(scope) = pila.last_mut() else { return }; // la raiz nunca se vacia (guarda len>1)
    if scope.contains(&nombre) {
        salida.push(aviso(ruta, ln, "clave JSON duplicada en el mismo objeto"));
    } else { scope.push(nombre); }
}

/// Lee una cadena JSON empezando en su comilla inicial; deja `j` tras la comilla de cierre.
fn leer_cadena_corta(chars: &[char], j: &mut usize) -> String {
    let mut nombre = String::new();
    *j += 1;
    while *j < chars.len() && chars[*j] != '"' {
        if chars[*j] == '\\' { *j += 1; }
        if *j < chars.len() { nombre.push(chars[*j]); *j += 1; }
    }
    *j += 1;
    nombre
}

fn conf(ruta: &str, texto: &str) -> Vec<Hallazgo> {
    let lineas: Vec<&str> = texto.lines().collect();
    let mut salida = claves_duplicadas(ruta, &lineas);
    let (Some(nula), Some(con), Some(global), Some(ipc), Some(activo)) = (
        CSP_NULA.as_ref(), CON_CSP.as_ref(), GLOBAL_TAURI.as_ref(), IPC_PELIGROSO.as_ref(), ACTIVO.as_ref(),
    ) else { return salida };
    let mut vista_csp = false;
    let mut asset_pendiente: Option<usize> = None;
    for (i, linea) in lineas.iter().enumerate() {
        let ln = i + 1;
        if con.is_match(linea) { vista_csp = true; }
        if nula.is_match(linea) {
            salida.push(aviso(ruta, ln, "CSP nula: cualquier script inyectado se ejecuta; declara una CSP estricta"));
        }
        if global.is_match(linea) {
            salida.push(aviso(ruta, ln, "withGlobalTauri: true expone la API completa en window; quítalo"));
        }
        if ipc.is_match(linea) {
            salida.push(aviso(ruta, ln, "dangerousRemoteDomainIpcAccess abre el IPC a dominios remotos"));
        }
        // assetProtocol: la llave en una linea y su enable hasta 4 mas abajo (formato habitual).
        if linea.contains("\"assetProtocol\"") {
            if activo.is_match(linea) {
                salida.push(aviso(ruta, ln, "assetProtocol activo sin acotar: limita su scope a tus propios archivos"));
            } else { asset_pendiente = Some(ln); }
        } else if let Some(inicio) = asset_pendiente {
            if ln - inicio > 4 { asset_pendiente = None; }
            else if activo.is_match(linea) && linea.contains("\"enable\"") {
                salida.push(aviso(ruta, inicio, "assetProtocol activo sin acotar: limita su scope a tus propios archivos"));
                asset_pendiente = None;
            }
        }
    }
    if !vista_csp {
        let donde = lineas.iter().position(|l| l.contains("\"security\""));
        salida.push(aviso(ruta, donde.map_or(1, |i| i + 1),
            "sin CSP declarada: Tauri permite todo el contenido; declara una CSP estricta como la de glory-web"));
    }
    salida
}

fn capabilities(ruta: &str, texto: &str) -> Vec<Hallazgo> {
    let lineas: Vec<&str> = texto.lines().collect();
    let mut salida = claves_duplicadas(ruta, &lineas);
    let Some(malo) = PERMISO_MALO.as_ref() else { return salida };
    // remote.urls solo es peligroso si la capability da permisos de riesgo (shell/fs/http/core):
    // una webview remota acotada a comandos propios (p. ej. login social) es el uso legitimo.
    let mut urls_remotas: Option<usize> = None;
    let mut permiso_riesgoso = false;
    let mut remoto = false;
    for (i, linea) in lineas.iter().enumerate() {
        let ln = i + 1;
        if linea.contains("\"remote\"") { remoto = true; }
        if remoto && linea.contains("\"urls\"") { urls_remotas = Some(ln); remoto = false; }
        if ["\"shell:", "\"fs:", "\"http:", "\"core:"].iter().any(|p| linea.contains(p)) {
            permiso_riesgoso = true;
        }
        if malo.is_match(linea) {
            salida.push(aviso(ruta, ln, "permiso peligroso en capabilities: shell:allow-execute o fs:allow-* abren ejecución/archivos"));
        }
    }
    if permiso_riesgoso {
        if let Some(ln) = urls_remotas {
            salida.push(aviso(ruta, ln, "capability remota (remote.urls) con permisos de riesgo: una web externa con permisos locales"));
        }
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sg124_conf_insegura_dispara_y_la_estricta_no() {
        let mala = "{\n  \"app\": { \"withGlobalTauri\": true, \"security\": { \"csp\": null } }\n}\n";
        let h = conf("src-tauri/tauri.conf.json", mala);
        assert!(h.iter().any(|x| x.mensaje.contains("CSP nula")));
        assert!(h.iter().any(|x| x.mensaje.contains("withGlobalTauri")));
        let buena = "{\n  \"app\": { \"security\": { \"csp\": \"default-src 'self'\" } }\n}\n";
        assert!(conf("src-tauri/tauri.conf.json", buena).is_empty());
        let sin_csp = "{\n  \"app\": { \"security\": {} }\n}\n";
        assert!(conf("src-tauri/tauri.conf.json", sin_csp).iter().any(|x| x.mensaje.contains("sin CSP")));
    }

    #[test]
    fn sg124_capability_remota_y_shell_disparan() {
        let mala = "{\n  \"remote\": { \"urls\": [\"https://x\"] },\n  \"permissions\": [\"shell:allow-execute\"]\n}\n";
        let h = capabilities("src-tauri/capabilities/default.json", mala);
        assert_eq!(h.len(), 2, "{h:?}");
        let buena = "{\n  \"permissions\": [\"core:default\"]\n}\n";
        assert!(capabilities("src-tauri/capabilities/default.json", buena).is_empty());
    }

    #[test]
    fn sg124_clave_duplicada_dispara() {
        let texto = "{\n  \"a\": 1,\n  \"b\": { \"a\": 2 },\n  \"a\": 3\n}\n";
        let h = claves_duplicadas("x.json", &texto.lines().collect::<Vec<_>>());
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].linea, 4);
    }
}
