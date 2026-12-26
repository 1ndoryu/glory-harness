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
            salida.extend(revisar(&rel, &texto));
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
        salida.extend(revisar(&rel, &texto));
        if texto.contains("[workspace]") || rel == "Cargo.toml" { salida.extend(eficiencia(raiz, &rel, &texto)); }
    }
    salida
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
fn dependencias_peligrosas(ruta: &str, texto: &str) -> Vec<Hallazgo> {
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
            let full = tokio.get("features").and_then(toml::Value::as_array)
                .is_some_and(|fs| fs.iter().any(|f| f.as_str() == Some("full")));
            if full {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("tokio"),
                    "`tokio = full` compila todo el runtime: pide solo las features usadas"));
            }
        }
        if let Some(req) = deps.get("reqwest") {
            let sin_default = req.get("default-features").and_then(toml::Value::as_bool) == Some(false);
            let nativo = req.get("features").and_then(toml::Value::as_array)
                .is_some_and(|fs| fs.iter().any(|f| f.as_str() == Some("native-tls")));
            if nativo {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("reqwest"),
                    "`reqwest` con native-tls: usa rustls-tls para no arrastrar OpenSSL del sistema"));
            } else if !sin_default {
                salida.push(Hallazgo::nuevo(NOMBRE, ruta, linea_de("reqwest"),
                    "`reqwest` con features por defecto: usa `default-features = false` + rustls-tls"));
            }
        }
    }
    salida
}

/// Los hallazgos de un manifiesto concreto, en el formato común.
fn revisar(ruta: &str, texto: &str) -> Vec<Hallazgo> {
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
        // `path` que sale del directorio del paquete: ata el repo a una carpeta de una máquina.
        if limpia.contains("path =") && limpia.contains("../..") {
            salida.push(Hallazgo::nuevo(NOMBRE, ruta, ln, "`path` sale del workspace; declara la dependencia arriba"));
        }
    }
    salida.extend(dependencias_peligrosas(ruta, texto));
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// SG-127: tokio full y reqwest default/native-tls avisan; rustls con defaults fuera no.
    #[test]
    fn sg127_tokio_full_y_reqwest_default_avisan() {
        let texto = "[dependencies]\ntokio = { version = \"1\", features = [\"full\"] }\nreqwest = \"0.12\"\n";
        let h = dependencias_peligrosas("Cargo.toml", texto);
        assert_eq!(h.len(), 2, "{h:?}");
        let bien = "[dependencies]\ntokio = { version = \"1\", features = [\"rt-multi-thread\", \"macros\"] }\nreqwest = { version = \"0.12\", default-features = false, features = [\"rustls-tls\"] }\n";
        assert!(dependencias_peligrosas("Cargo.toml", bien).is_empty());
        let nativo = "[dependencies]\nreqwest = { version = \"0.12\", features = [\"native-tls\"] }\n";
        let h = dependencias_peligrosas("Cargo.toml", nativo);
        assert_eq!(h.len(), 1);
        assert!(h[0].mensaje.contains("native-tls"));
    }

    #[test]
    fn marca_version_abierta_git_sin_revision_y_path_externo() {
        let texto = "[dependencies]\na = { version = \"*\" }\nb = { git = \"https://x/y\" }\nc = { path = \"../../fuera\" }\nd = { version = \"1.2\", git = \"https://x/y\", rev = \"abc\" }\n";
        let h = revisar("Cargo.toml", texto);
        assert_eq!(h.len(), 3, "{h:?}");
        assert!(h.iter().all(|x| x.linea >= 2 && x.linea <= 4));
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
