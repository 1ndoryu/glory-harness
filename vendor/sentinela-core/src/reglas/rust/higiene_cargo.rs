/*! `higiene-cargo`: un `Cargo.toml` que no se puede reconstruir igual dentro de un año.

[por que existe] `clippy` no mira manifiestos y el build de hoy no dice nada del de mañana: una
dependencia en `*` o una rama git sin `rev` resuelven a otra cosa en cada máquina. Un `path` que
sale del workspace ata el repo a una carpeta del portátil.

[por que es una regla de árbol] Los manifiestos no son lenguaje fuente (`.toml` queda fuera del
motor léxico), así que el motor la llama una vez con la raíz y ella recorre los `Cargo.toml`. */

use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::hallazgo::Hallazgo;

pub const NOMBRE: &str = "higiene-cargo";

pub struct HigieneCargo;

/// `Cargo.toml` del árbol, sin dependencias ni salidas de build.
///
/// [por que `filtro`] En una pasada parcial (`sentinela check` con rutas o alcance) el motor solo
/// recibe las rutas tocadas y los manifiestos no son fuente: recorrer el árbol entero reportaba
/// deuda heredada de manifiestos que el cambio no toca (`motor-estado/Cargo.toml:12`) en cada
/// pasada. `None` es la pasada completa (`analizar_arbol`, `--all`, `check --todos`): todos los
/// manifiestos. `Some(rutas)` limita a los `Cargo.toml` de esas rutas; si el cambio no toca
/// ninguno, la parte de higiene calla; pero la eficiencia de perfiles se comprueba siempre
/// (SG-17, decisión 2026-12-21): bloquear un perfil flojo no debe depender de tocar el manifiesto.
/// Todos los `Cargo.toml` del árbol, sin dependencias ni salidas de build.
fn todos_los_manifiestos(raiz: &Path) -> Vec<PathBuf> {
    let mut rutas: Vec<PathBuf> = Vec::new();
    let caminata = WalkBuilder::new(raiz).hidden(false).git_ignore(true)
        .filter_entry(|e| e.depth() == 0 || !crate::descubrir::es_tecnico(e.path()))
        .build();
    for entrada in caminata.flatten() {
        if entrada.file_name() == "Cargo.toml" && entrada.file_type().is_some_and(|t| t.is_file()) {
            rutas.push(entrada.path().to_path_buf());
        }
    }
    rutas.sort();
    rutas
}

pub fn hallazgos(raiz: &Path, filtro: Option<&[String]>) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    if let Some(tocadas) = filtro {
        // La lista puede venir de la CLI: se resuelve y se exige dentro de la raíz.
        let Ok(base) = raiz.canonicalize() else { return salida };
        let mut manifiestos: Vec<std::path::PathBuf> = Vec::new();
        for r in tocadas.iter().filter(|r| r.rsplit('/').next() == Some("Cargo.toml")) {
            let Ok(absoluta) = base.join(r).canonicalize() else { continue };
            if absoluta.starts_with(&base) { manifiestos.push(absoluta); }
        }
        manifiestos.sort();
        for ruta in manifiestos {
            let Ok(texto) = std::fs::read_to_string(&ruta) else { continue };
            let rel = ruta.strip_prefix(&base).unwrap_or(&ruta).to_string_lossy().replace('\\', "/");
            let ws = deps_del_workspace(&base, &ruta);
            salida.extend(revisar_con_ws(&rel, &texto, ws.as_ref()));
        }
        // SG-17: la eficiencia no espera a que la tarea toque el manifiesto.
        for ruta in todos_los_manifiestos(&base) {
            let Ok(texto) = std::fs::read_to_string(&ruta) else { continue; };
            let rel = ruta.strip_prefix(&base).unwrap_or(&ruta).to_string_lossy().replace('\\', "/");
            if texto.contains("[workspace]") || rel == "Cargo.toml" { salida.extend(eficiencia(&base, &rel, &texto)); }
        }
        return salida;
    }
    let rutas = todos_los_manifiestos(raiz);
    for ruta in rutas {
        let Ok(texto) = std::fs::read_to_string(&ruta) else { continue };
        let rel = ruta.strip_prefix(raiz).unwrap_or(&ruta).to_string_lossy().replace('\\', "/");
        let ws = deps_del_workspace(raiz, &ruta);
        salida.extend(revisar_con_ws(&rel, &texto, ws.as_ref()));
        if texto.contains("[workspace]") || rel == "Cargo.toml" { salida.extend(eficiencia(raiz, &rel, &texto)); }
    }
    salida
}

/// `[workspace.dependencies]` del manifiesto raíz que hereda `manifiesto`, si lo hay.
///
/// [por que] Un crate con `reqwest.workspace = true` no repite `default-features` ni `features`:
/// se heredan del manifiesto raíz. Sin resolverlo, el crate parecía traer los defaults de reqwest
/// aunque el workspace ya pidiera `default-features = false` + `rustls-tls` (falso positivo).
fn deps_del_workspace(raiz: &Path, manifiesto: &Path) -> Option<toml::Value> {
    let mut dir = manifiesto.parent()?.to_path_buf();
    loop {
        if let Some(deps) = deps_raiz_en(&dir) { return Some(deps); }
        if dir == raiz || !dir.pop() { return None; }
    }
}

/// `[workspace.dependencies]` del `Cargo.toml` de una carpeta, si declara workspace.
fn deps_raiz_en(dir: &Path) -> Option<toml::Value> {
    let texto = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?;
    let valor = texto.parse::<toml::Value>().ok()?;
    valor.get("workspace").and_then(|w| w.get("dependencies")).cloned()
}

/// Declaración heredada del workspace cuando la dependencia del crate dice `workspace = true`.
fn heredada<'a>(dep: &toml::Value, ws: Option<&'a toml::Value>, nombre: &str) -> Option<&'a toml::Value> {
    if dep.get("workspace").and_then(toml::Value::as_bool) != Some(true) { return None; }
    ws.and_then(|t| t.get(nombre))
}

fn tiene_feature(dep: &toml::Value, nombre: &str) -> bool {
    dep.get("features").and_then(toml::Value::as_array)
        .is_some_and(|fs| fs.iter().any(|f| f.as_str() == Some(nombre)))
}

/// `default-features = false` efectivo: manda el crate; si no lo declara, hereda del workspace.
fn sin_default_efectivo(dep: &toml::Value, ws_dep: Option<&toml::Value>) -> bool {
    if let Some(v) = dep.get("default-features").and_then(toml::Value::as_bool) { return !v; }
    ws_dep.and_then(|w| w.get("default-features")).and_then(toml::Value::as_bool) == Some(false)
}

/// Eficiencia de compilación: perfiles flojos cuestan RAM y minutos de más.
///
/// [por que solo en la raiz (workspace o crate suelto)] Los perfiles son globales: repetir el aviso en
/// cada crate multiplica el ruido sin añadir información.
fn eficiencia(raiz: &Path, ruta: &str, texto: &str) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    let mut aviso = |mensaje: &str| salida.push(Hallazgo::nuevo(NOMBRE, ruta, 1, mensaje));
    let Ok(valor) = texto.parse::<toml::Value>() else { return salida };
    let perfil = |nombre: &str| valor.get("profile").and_then(|p| p.get(nombre));
    let debug_ok = perfil("dev").and_then(|d| d.get("debug"))
        .is_some_and(|d| d.as_str().is_some_and(|s| s == "line-tables-only")
            || d.as_integer().is_some_and(|n| n <= 1));
    if !debug_ok {
        aviso("perfil dev sin `debug = \"line-tables-only\"` (o 0/1): full debug gasta disco y RAM");
    }
    let deps_ok = valor.get("profile").and_then(|p| p.get("dev"))
        .and_then(|d| d.get("package")).and_then(|p| p.get("*"))
        .and_then(|d| d.get("opt-level")).is_some_and(|v| v.as_integer().is_some_and(|n| n >= 1) || matches!(v.as_str(), Some("s" | "z")));
    if !deps_ok { aviso("perfil dev sin `[profile.dev.package.\"*\"] opt-level = 1`: las dependencias compilan sin optimizar"); }
    if let Some(release) = perfil("release") {
        // SG-119: `lto = true` equivale a fat en cargo.
        let fat = release.get("lto").is_some_and(|l| l.as_bool() == Some(true) || l.as_str() == Some("fat"));
        let cgu_uno = release.get("codegen-units").and_then(|c| c.as_integer()) == Some(1);
        if fat && release.get("codegen-units").is_none() {
            aviso("`lto = \"fat\"` sin `codegen-units`: OOM probable en la máquina; usa `thin` y `strip`");
        } else if fat && cgu_uno && perfil("release-rapido").is_none() {
            aviso("`lto = \"fat\"` con `codegen-units = 1` sin `[profile.release-rapido]`: los builds normales seran lentos; crea el perfil rapido");
        }
    }
    // SG-119: un crate suelto con edition 2021/2024 ya resuelve como 2/3 por defecto; no avisar.
    let edicion_ok = valor.get("package").and_then(|p| p.get("edition")).and_then(|e| e.as_str())
        .is_some_and(|e| e == "2021" || e == "2024");
    let resolver_ok = edicion_ok || valor.get("workspace").and_then(|w| w.get("resolver"))
        .and_then(|r| r.as_str()).is_some_and(|r| r == "2" || r == "3");
    if !resolver_ok { aviso("workspace sin `resolver = \"2\"`: mezcla versiones de dependencias"); }
    if raiz.join("target").is_dir() {
        aviso("`target/` dentro del árbol del repo: usa `CARGO_TARGET_DIR` en /var/tmp");
    }
    let config = raiz.join(".cargo/config.toml");
    if let Ok(texto) = std::fs::read_to_string(&config) {
        let jobs = texto.lines().find_map(|l| l.trim().strip_prefix("jobs")?.split('=').nth(1)
            .and_then(|n| n.trim().parse::<u32>().ok()));
        if jobs.is_some_and(|n| n > 16) {
            aviso("`.cargo/config.toml` con `jobs` alto: satura la máquina; limita `jobs` o usa un perfil de compilación acotado");
        }
    }
    salida
}

/// SG-127: dependencias que inflan el grafo o atan la compilacion al sistema anfitrion.
/// `tokio = full` y `reqwest` con defaults (native-tls/OpenSSL) se avisan al tocar el manifiesto.
fn dependencias_con_ws(ruta: &str, texto: &str, ws: Option<&toml::Value>) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    let Ok(valor) = texto.parse::<toml::Value>() else { return salida };
    let mut tablas: Vec<&toml::Value> = Vec::new();
    for clave in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(t) = valor.get(clave) { tablas.push(t); }
    }
    if let Some(targets) = valor.get("target").and_then(toml::Value::as_table) {
        for cfg in targets.values() {
            for clave in ["dependencies", "dev-dependencies", "build-dependencies"] {
                if let Some(t) = cfg.get(clave) { tablas.push(t); }
            }
        }
    }
    let linea_de = |nombre: &str| -> usize {
        texto.lines().position(|l| l.trim_start().starts_with(nombre)).map_or(1, |i| i + 1)
    };
    for tabla in tablas {
        let Some(deps) = tabla.as_table() else { continue };
        if let Some(tokio) = deps.get("tokio") {
            let base = heredada(tokio, ws, "tokio");
            let full = tiene_feature(tokio, "full") || base.is_some_and(|b| tiene_feature(b, "full"));
            if full {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("tokio"),
                    "`tokio = full` compila todo el runtime: pide solo las features usadas"));
            }
        }
        if let Some(req) = deps.get("reqwest") {
            let base = heredada(req, ws, "reqwest");
            let nativo = tiene_feature(req, "native-tls") || base.is_some_and(|b| tiene_feature(b, "native-tls"));
            if nativo {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("reqwest"),
                    "`reqwest` con native-tls: usa rustls-tls para no arrastrar OpenSSL del sistema"));
            } else if !sin_default_efectivo(req, base) {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("reqwest"),
                    "`reqwest` con features por defecto: usa `default-features = false` + rustls-tls"));
            }
        }
    }
    salida
}

/// Valor entre comillas de `path = "..."` en una línea de manifiesto.
fn valor_de_path(linea: &str) -> Option<String> {
    let i = linea.find("path =")? + "path =".len();
    let resto = linea.get(i..)?.trim_start();
    let quote = resto.chars().next()?;
    if quote != '"' && quote != '\'' { return None; }
    let cuerpo = resto.get(1..)?;
    let fin = cuerpo.find(quote)?;
    cuerpo.get(..fin).map(|s| s.to_owned())
}

/// ¿El `path` de una dependencia sale de la raíz del repo (el directorio de `raiz`)?
/// `ruta` es el `Cargo.toml` relativo al repo; `dep` es el path declarado.
fn sale_del_repo(ruta_manifiesto: &str, dep: &str) -> bool {
    let normalizada = ruta_manifiesto.replace('\\', "/");
    let dir = normalizada.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let mut profundidad: isize = dir.split('/').filter(|s| !s.is_empty() && *s != ".").count() as isize;
    for parte in dep.replace('\\', "/").split('/') {
        match parte {
            "" | "." => {}
            ".." => {
                profundidad -= 1;
                if profundidad < 0 { return true; }
            }
            _ => profundidad += 1,
        }
    }
    false
}
/// Los hallazgos de un manifiesto concreto, en el formato común.
fn revisar_con_ws(ruta: &str, texto: &str, ws: Option<&toml::Value>) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    for (i, linea) in texto.split('\n').enumerate() {
        let ln = i + 1;
        let limpia = linea.trim();
        if limpia.starts_with('#') { continue; }
        // `version = "*"` o rangos abiertos (`>=1`) dejan que cada build resuelva distinto.
        if let Some(p) = limpia.find("version") {
            let resto = limpia.get(p + "version".len()..).unwrap_or("");
            if resto.contains('=') && (resto.contains("\"*\"") || resto.contains("'>=") || resto.contains("\">=")) {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, ln, "versión abierta: fija una versión o un rango acotado"));
                continue;
            }
        }
        // Rama git sin `rev` ni `tag`: el mismo `lock` no basta, el remoto puede moverse.
        if limpia.contains("git =") && !limpia.contains("rev =") && !limpia.contains("tag =") && !limpia.contains("branch =") {
            salida.push(Hallazgo::nuevo(NOMBRE, ruta, ln, "dependencia git sin `rev`/`tag`/`branch`: no es reproducible"));
            continue;
        }
        // `path` que sale del repo: ata el repo a una carpeta de una máquina. Un path relativo
        // dentro del repo (p. ej. un workspace anidado que usa un crate hermano) es legítimo.
        if let Some(dep) = valor_de_path(limpia) {
            if sale_del_repo(ruta, &dep) {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, ln, "`path` sale del repo; declara la dependencia arriba"));
            }
        }
    }
    salida.extend(dependencias_con_ws(ruta, texto, ws));
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// SG-127: tokio full y reqwest default/native-tls avisan; rustls con defaults fuera no.
    #[test]
    fn sg127_tokio_full_y_reqwest_default_avisan() {
        let texto = "[dependencies]\ntokio = { version = \"1\", features = [\"full\"] }\nreqwest = \"0.12\"\n";
        let h = dependencias_con_ws("Cargo.toml", texto, None);
        assert_eq!(h.len(), 2, "{h:?}");
        let bien = "[dependencies]\ntokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\"] }\nreqwest = { version = \"0.12\", default-features = false, features = [\"rustls-tls\"] }\n";
        assert!(dependencias_con_ws("Cargo.toml", bien, None).is_empty());
        let nativo = "[dependencies]\nreqwest = { version = \"0.12\", features = [\"native-tls\"] }\n";
        let h = dependencias_con_ws("Cargo.toml", nativo, None);
        assert_eq!(h.len(), 1);
        assert!(h[0].mensaje.contains("native-tls"));
    }

    /// `workspace = true` hereda `default-features`/`features` del manifiesto raíz: si el
    /// workspace ya pide rustls sin defaults, el crate no avisa (falso positivo en coolify-manager-rs).
    #[test]
    fn workspace_true_hereda_default_features_y_features_del_raiz() {
        let raiz = "[workspace]\nmembers = [\"a\"]\nresolver = \"2\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n[workspace.dependencies]\nreqwest = { version = \"0.12\", default-features = false, features = [\"json\", \"rustls-tls\"] }\ntokio = { version = \"1\", features = [\"rt-multi-thread\"] }\n";
        let dir = temporal("ws-hereda", raiz);
        let sub = dir.join("a");
        std::fs::create_dir_all(&sub).ok();
        let crate_ok = "[package]\nname = \"a\"\nversion = \"0.1.0\"\n[dependencies]\nreqwest = { workspace = true }\ntokio = { workspace = true, features = [\"macros\"] }\n";
        std::fs::write(sub.join("Cargo.toml"), crate_ok).ok();
        let h = hallazgos(&dir, None);
        assert!(h.is_empty(), "el workspace ya pide rustls sin defaults: {h:?}");
        // Si el workspace declara reqwest con defaults, el crate hereda el aviso.
        std::fs::write(dir.join("Cargo.toml"), raiz.replace("default-features = false, ", "")).ok();
        let h = hallazgos(&dir, None);
        assert_eq!(h.len(), 1, "{h:?}");
        assert!(h[0].ruta == "a/Cargo.toml" && h[0].mensaje.contains("features por defecto"), "{h:?}");
        // El crate puede apagar los defaults por su cuenta aunque el workspace no lo haga.
        std::fs::write(sub.join("Cargo.toml"), "[package]\nname = \"a\"\nversion = \"0.1.0\"\n[dependencies]\nreqwest = { workspace = true, default-features = false }\n").ok();
        assert!(hallazgos(&dir, None).is_empty(), "default-features = false del crate manda");
        // Un `workspace = true` sin declaración en el raíz no se puede verificar: avisa.
        std::fs::write(dir.join("Cargo.toml"), "[workspace]\nmembers = [\"a\"]\nresolver = \"2\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n").ok();
        std::fs::write(sub.join("Cargo.toml"), crate_ok).ok();
        assert_eq!(hallazgos(&dir, None).len(), 1, "sin declaración raíz avisa");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn marca_version_abierta_git_sin_revision_y_path_externo() {
        let texto = "[dependencies]\na = { version = \"*\" }\nb = { git = \"https://x/y\" }\nc = { path = \"../../fuera\" }\nd = { version = \"1.2\", git = \"https://x/y\", rev = \"abc\" }\n";
        let h = revisar_con_ws("Cargo.toml", texto, None);
        assert_eq!(h.len(), 3, "{h:?}");
        assert!(h.iter().all(|x| x.linea >= 2 && x.linea <= 4));
    }

    /// Un crate hermano dentro del repo (workspace anidado) no es un path externo; solo sale
    /// del repo si los `..` superan la profundidad del manifiesto.
    #[test]
    fn path_de_crate_hermano_no_avisa_pero_salir_del_repo_si() {
        let hermano = "[dependencies]\nlowan-core = { path = \"../../crates/lowan-core\" }\n";
        assert!(revisar_con_ws("escritorio/src-tauri/Cargo.toml", hermano, None).is_empty(), "hermano dentro del repo");
        let fuera = "[dependencies]\nlowan-core = { path = \"../../../fuera\" }\n";
        let h = revisar_con_ws("escritorio/src-tauri/Cargo.toml", fuera, None);
        assert_eq!(h.len(), 1, "{h:?}");
        assert!(h[0].mensaje.contains("sale del repo"), "{}", h[0].mensaje);
        assert!(revisar_con_ws("crates/a/Cargo.toml", "[dependencies]\nb = { path = \"../b\" }\n", None).is_empty(), "hermano en raíz");
        assert!(revisar_con_ws("crates/a/Cargo.toml", "[dependencies]\nb = { path = \"../../fuera\" }\n", None).is_empty(), "a dos niveles queda en la raíz del repo");
        assert_eq!(revisar_con_ws("crates/a/Cargo.toml", "[dependencies]\nb = { path = \"../../../fuera\" }\n", None).len(), 1, "escapa de la raíz");
    }
    fn temporal(nombre: &str, contenido: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sentinela-cargo-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(dir.join("Cargo.toml"), contenido).ok();
        dir
    }

    /// El manifiesto de una copia de terceros no se revisa: no es deuda propia.
    #[test]
    fn el_manifiesto_de_una_copia_ajena_no_entra() {
        let base = "[package]\nname = \"x\"\nversion = \"0.1.0\"\n[workspace]\nresolver = \"2\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n[dependencies]\na = { version = \"*\" }\n";
        let dir = temporal("ajeno", base);
        let ajeno = dir.join("data").join("referencias-cli").join("lib");
        std::fs::create_dir_all(&ajeno).ok();
        std::fs::write(ajeno.join("Cargo.toml"), "[package]\nname = \"a\"\nversion = \"*\"\n").ok();
        let encontrados = hallazgos(&dir, None);
        assert_eq!(encontrados.len(), 1, "solo el propio: {encontrados:?}");
        assert!(encontrados[0].ruta == "Cargo.toml", "{:?}", encontrados[0].ruta);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// En pasada parcial solo se revisan los manifiestos tocados: la deuda heredada de otro
    /// `Cargo.toml` no puede aparecer en cada `check` de un cambio que no lo toca.
    #[test]
    fn en_pasada_parcial_solo_mira_los_manifiestos_tocados() {
        let base = "[package]\nname = \"x\"\nversion = \"0.1.0\"\n[workspace]\nresolver = \"2\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n";
        let dir = temporal("parcial", base);
        let sub = dir.join("sub");
        std::fs::create_dir_all(&sub).ok();
        std::fs::write(sub.join("Cargo.toml"), "[package]\nname = \"s\"\nversion = \"*\"\n").ok();
        let solo_raiz = vec!["Cargo.toml".to_owned()];
        assert!(hallazgos(&dir, Some(&solo_raiz)).is_empty(), "el manifiesto tocado está limpio");
        let nadie = vec!["src/a.rs".to_owned()];
        assert!(hallazgos(&dir, Some(&nadie)).is_empty(), "sin Cargo.toml tocado, calla: {nadie:?}");
        let ambos = vec!["Cargo.toml".to_owned(), "sub/Cargo.toml".to_owned()];
        let h = hallazgos(&dir, Some(&ambos));
        assert_eq!(h.len(), 1, "solo el tocado con `*`: {h:?}");
        assert_eq!(h[0].ruta, "sub/Cargo.toml");
        assert_eq!(hallazgos(&dir, None).len(), 1, "la pasada completa sigue viendo el árbol");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_workspace_sin_perfiles_avisa_de_la_eficiencia() {
        let dir = temporal("flojo", "[workspace]\nmembers = [\"a\"]\n");
        let avisos = eficiencia(&dir, "Cargo.toml", &std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default());
        assert_eq!(avisos.len(), 3, "dev, dependencias y resolver: {avisos:?}");
        // Con `target/` en el árbol y `lto` gordo, dos avisos más.
        std::fs::create_dir_all(dir.join("target")).ok();
        std::fs::create_dir_all(dir.join(".cargo")).ok();
        std::fs::write(dir.join(".cargo/config.toml"), "[build]\njobs = 64\n").ok();
        let gordo = "[workspace]\nmembers = [\"a\"]\n[profile.release]\nlto = \"fat\"\n";
        let mas = eficiencia(&dir, "Cargo.toml", gordo);
        assert!(mas.iter().any(|h| h.mensaje.contains("target/")), "{mas:?}");
        let jobs = mas.iter().find(|h| h.mensaje.contains("jobs")).unwrap_or_else(|| panic!("sin aviso de jobs: {mas:?}"));
        assert!(!jobs.mensaje.contains("cm-") && !jobs.mensaje.contains("VPS"), "mensaje neutro: {}", jobs.mensaje);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_workspace_bien_perfilado_no_avisa() {
        let texto = "[workspace]\nmembers = [\"a\"]\nresolver = \"2\"\n\
[profile.dev]\ndebug = \"line-tables-only\"\n\
[profile.dev.package.\"*\"]\nopt-level = 1\n\
[profile.release]\nlto = \"thin\"\n";
        let dir = temporal("fino", texto);
        assert!(eficiencia(&dir, "Cargo.toml", texto).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_eficiencia_se_comprueba_aunque_no_se_toque_el_manifiesto() {
        // SG-17: pasada parcial con rutas que no incluyen el Cargo.toml.
        let flojo = "[workspace]\nmembers = [\"a\"]\nresolver = \"2\"\n[profile.dev.package.\"*\"]\nopt-level = 0\n";
        let dir = temporal("sg17", flojo);
        let parcial = hallazgos(&dir, Some(&["src/main.rs".to_owned()]));
        assert!(parcial.iter().any(|h| h.mensaje.contains("debug")), "{parcial:?}");
        assert!(parcial.iter().any(|h| h.mensaje.contains("opt-level = 1")), "{parcial:?} opt-level 0 no vale");
        // Y un crate suelto sin [workspace] tampoco escapa en la pasada completa.
        let suelto = temporal("sg17-suelto", "[package]\nname = \"x\"\n");
        let completa = hallazgos(&suelto, None);
        assert!(completa.iter().any(|h| h.mensaje.contains("debug")), "{completa:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&suelto);
    }

    #[test]
    fn sg119_resolver_por_edicion_y_lto_true_fat_cgu1() {
        let dir = temporal("sg119", "[package]\nname = \"x\"\nedition = \"2021\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n");
        let texto = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
        assert!(eficiencia(&dir, "Cargo.toml", &texto).is_empty(), "edition 2021 no avisa de resolver");
        let dir24 = temporal("sg119-24", "[package]\nname = \"x\"\nedition = \"2024\"\n[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n");
        let texto24 = std::fs::read_to_string(dir24.join("Cargo.toml")).unwrap_or_default();
        assert!(eficiencia(&dir24, "Cargo.toml", &texto24).is_empty(), "edition 2024 no avisa de resolver");
        let dirws = temporal("sg119-ws", "[workspace]\nmembers = [\"a\"]\n");
        let ws = eficiencia(&dirws, "Cargo.toml", "[workspace]\nmembers = [\"a\"]\n");
        assert!(ws.iter().any(|h| h.mensaje.contains("resolver")), "workspace sin resolver si avisa: {ws:?}");
        let base = "[profile.dev]\ndebug = \"line-tables-only\"\n[profile.dev.package.\"*\"]\nopt-level = 1\n[profile.release]\nlto = true\n";
        let lto_true = eficiencia(&dir, "Cargo.toml", base);
        assert!(lto_true.iter().any(|h| h.mensaje.contains("codegen-units")), "lto = true cuenta como fat: {lto_true:?}");
        let cgu1 = format!("{base}codegen-units = 1\n");
        let sin_rapido = eficiencia(&dir, "Cargo.toml", &cgu1);
        assert!(sin_rapido.iter().any(|h| h.mensaje.contains("release-rapido")), "fat+cgu1 sin release-rapido avisa: {sin_rapido:?}");
        let con_rapido = eficiencia(&dir, "Cargo.toml", &format!("{cgu1}[profile.release-rapido]\ninherits = \"release\"\n"));
        assert!(!con_rapido.iter().any(|h| h.mensaje.contains("codegen-units = 1")), "con release-rapido calla: {con_rapido:?}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir24);
        let _ = std::fs::remove_dir_all(&dirws);
    }
}
