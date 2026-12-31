/*! Descubrimiento de archivos con `ignore`: respeta `.gitignore` y salta lo que no es fuente.

[por que `ignore` y no un recorrido propio] El crate ya implementa la precedencia de
`.gitignore`/`.git/info/exclude`, los directorios anidados y los enlaces simbólicos con ciclo
protegido. Escribirlo aquí sería una copia peor.

Lo que se salta no es configurable por proyecto (invariante §3.1): las exclusiones técnicas son
universales para que dos repos comparables den el mismo resultado. */

use std::path::{Path, PathBuf};

use ignore::WalkBuilder;

use crate::lenguaje::Lenguaje;

/// Nombre del archivo de exclusión propia del proyecto o de una carpeta.
pub const ARCHIVO_IGNORAR: &str = ".sentinelaignore";

/// Tecnología que nunca se analiza: es salida de un build o una dependencia, no código propio.
const DIRS_TECNICOS: &[&str] = &[
    "target", "node_modules", "dist", "dist-server", "out", "build", ".git", ".sentinel",
    ".quality-reports", ".next", ".vite", "coverage", "vendor",
    // `.freebuff` es el borrador de los agentes: pruebas y sondas de un rato, no código servido.
    ".freebuff",
];

/// Copias de terceros y material archivado dentro de un proyecto: tampoco son código propio.
///
/// [por que se filtran] Antes sumaban **13 540 de los 20 218 hallazgos** del barrido del taller
/// (13 111 en `glory-harness/data/referencias-cli/`, que son fuentes de `vscode`, `opencode` y
/// similares) y 11 de los 25 segundos que tardaba el barrido completo. Ninguna regla puede
/// arreglar ese código: solo infla el total y esconde el ruido propio.
const DIRS_AJENOS: &[&str] = &[
    "referencias-cli", ".quality-tools", "_archivo", "_archivado", "third_party", "third-party",
];

/// Archivo generado, de datos o de terceros que jamás se lee.
///
/// Público para que las reglas que recorren el árbol por su cuenta (por ejemplo `higiene-cargo`
/// con los `Cargo.toml`) apliquen la misma lista y no analicen copias ajenas.
pub fn es_tecnico(ruta: &Path) -> bool {
    let nombre = ruta.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if matches!(nombre, "package-lock.json" | "Cargo.lock" | "pnpm-lock.yaml" | "yarn.lock" | "bun.lockb") {
        return true;
    }
    // `*.min.js`, `*.min.css`, mapas de fuente y binarios.
    if nombre.contains(".min.") || nombre.ends_with(".map") { return true; }
    // Los testigos (`tests/fixtures/<regla>/malo.*`) son código malo a propósito: analizarlos
    // haría que la autovigilancia fallara siempre por su propia razón de existir.
    let partes: Vec<&str> = ruta.components().filter_map(|c| c.as_os_str().to_str()).collect();
    // Un directorio llamado `fixtures` es dato de prueba, esté donde esté (`tests/fixtures`,
    // `tools/<herramienta>/fixtures/equivalence`): su código es malo a propósito.
    if partes.contains(&"fixtures") { return true; }
    ruta.components().any(|c| {
        c.as_os_str().to_str().is_some_and(|s| DIRS_TECNICOS.contains(&s) || DIRS_AJENOS.contains(&s))
    })
}

/// ¿El nombre de una carpeta es técnico, ajeno u oculto? Para recorridos propios sin `ignore`.
pub fn dir_tecnico(nombre: &str) -> bool {
    nombre.starts_with('.') || DIRS_TECNICOS.contains(&nombre) || DIRS_AJENOS.contains(&nombre)
}

pub struct Descubierto {
    /// Relativa a la raíz, con `/` como separador.
    pub ruta: String,
    pub absoluta: PathBuf,
    pub bytes: u64,
}

/// ¿El `.sentinelaignore` de `dir` existe y no declara ningún patrón (solo comentarios o blancos)?
///
/// [por que] Un archivo vacío en una subcarpeta es la forma corta de pedir «ignora todo esto».
/// En la raíz esa misma regla apagaría el análisis del proyecto entero por accidente, así que
/// allí no se aplica y `descubrir` avisa.
fn ignorar_vacio(dir: &Path) -> bool {
    let Ok(texto) = std::fs::read_to_string(dir.join(ARCHIVO_IGNORAR)) else { return false };
    !texto.lines().any(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#')
    })
}

/// ¿La ruta absoluta cae en una exclusión de algún `.sentinelaignore` entre `raiz` y ella?
///
/// [por que lo más profundo manda] Igual que `.gitignore`: el archivo de una subcarpeta gana al de
/// la raíz. Un `.sentinelaignore` vacío o solo comentarios en una subcarpeta ignora todo su
/// contenido; en la raíz no ignora el proyecto.
pub fn excluido_por_sentinela(raiz: &Path, absoluta: &Path) -> bool {
    let (Ok(base), Ok(abs)) = (raiz.canonicalize(), absoluta.canonicalize()) else { return false };
    if !abs.starts_with(&base) || abs == base { return false; }
    let mut dir = abs.parent();
    while let Some(d) = dir {
        if !d.starts_with(&base) { break; }
        let archivo = d.join(ARCHIVO_IGNORAR);
        if archivo.is_file() {
            if ignorar_vacio(d) {
                if d != base { return true; }
            } else if let Some(ignora) = coincide_sentinela(&archivo, d, &abs) {
                return ignora;
            }
        }
        if d == base { break; }
        dir = d.parent();
    }
    false
}

/// `Some(true)` si un patrón del archivo excluye la ruta, `Some(false)` si la reincluye, `None` si
/// no la nombra.
fn coincide_sentinela(archivo: &Path, dir: &Path, abs: &Path) -> Option<bool> {
    use ignore::gitignore::GitignoreBuilder;
    use ignore::Match;
    let mut constructor = GitignoreBuilder::new(dir);
    let _ = constructor.add(archivo);
    let reglas = constructor.build().ok()?;
    // `matched_path_or_any_parents`: un patrón de carpeta (`.archivado/`) excluye lo que contiene.
    match reglas.matched_path_or_any_parents(abs, false) {
        Match::Ignore(_) => Some(true),
        Match::Whitelist(_) => Some(false),
        Match::None => None,
    }
}

/// Archivos fuente bajo `raiz`, ordenados por ruta (el orden importa: dos pasadas deben coincidir).
pub fn descubrir(raiz: &Path) -> Vec<Descubierto> {
    descubrir_con(raiz, |ruta| Lenguaje::de(ruta).es_fuente())
}

/// HTML estático del proyecto (excluye build y dependencias): sus clases son usos reales del CSS.
pub fn descubrir_html(raiz: &Path) -> Vec<Descubierto> {
    descubrir_con(raiz, |ruta| {
        ruta.extension().is_some_and(|e| e.eq_ignore_ascii_case("html"))
    })
}

fn descubrir_con(raiz: &Path, acepta: impl Fn(&Path) -> bool) -> Vec<Descubierto> {
    let mut salida: Vec<Descubierto> = Vec::new();
    let raiz_propia = raiz.to_path_buf();
    // Un `.sentinelaignore` vacío en la raíz no ignora el proyecto entero: se avisa una línea.
    if raiz.join(ARCHIVO_IGNORAR).is_file() && ignorar_vacio(raiz) {
        eprintln!("sentinela: {ARCHIVO_IGNORAR} vacío en la raíz de {}: no ignora el proyecto; añade patrones o ponlo en una subcarpeta", raiz.display());
    }
    let caminata = WalkBuilder::new(raiz)
        .hidden(false)          // `.env` y `.github` sí importan; `.git` cae por `es_tecnico`.
        .git_ignore(true)
        .git_global(false)      // el global del usuario no debe cambiar el resultado entre máquinas
        .git_exclude(true)
        // `.sentinelaignore` vale también fuera de un repo git (réplicas del taller y la raíz
        // del área, que no son repos): sin esto solo se aplicaría dentro de un `.git`.
        .require_git(false)
        .add_custom_ignore_filename(ARCHIVO_IGNORAR)
        .filter_entry(move |e| {
            let p = e.path();
            if p == raiz_propia { return true; }
            if es_tecnico(p) { return false; }
            // Subcarpeta con `.sentinelaignore` vacío: se ignora entera, sin recorrer su interior.
            if p.is_dir() && ignorar_vacio(p) { return false; }
            true
        })
        .build();

    for entrada in caminata.flatten() {
        let ruta = entrada.path();
        if !entrada.file_type().is_some_and(|t| t.is_file()) { continue; }
        if !acepta(ruta) { continue; }
        let bytes = entrada.metadata().map(|m| m.len()).unwrap_or(0);
        let rel = ruta.strip_prefix(raiz).unwrap_or(ruta).to_string_lossy().replace('\\', "/");
        salida.push(Descubierto { ruta: rel, absoluta: ruta.to_path_buf(), bytes });
    }
    salida.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    salida
}

/// Archivos pasados por `--touched-stdin`, normalizados y sin los que no son fuente.
pub fn filtrar_tocados(raiz: &Path, lineas: impl Iterator<Item = String>) -> Vec<Descubierto> {
    // [por que canonicalizar] La lista la escribe un agente: un `../..` no debe poder leer fuera
    // del repo. Se resuelve y se exige que siga dentro de la raíz ya resuelta.
    let base = raiz.canonicalize().unwrap_or_else(|_| raiz.to_path_buf());
    let mut salida: Vec<Descubierto> = lineas
        .map(|l| l.trim().to_owned())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let pedida = PathBuf::from(&l);
            let absoluta = if pedida.is_absolute() { pedida } else { base.join(pedida) };
            let absoluta = absoluta.canonicalize().ok()?;
            absoluta.starts_with(&base).then_some(absoluta)
        })
        .filter(|p| !es_tecnico(p) && !excluido_por_sentinela(&base, p) && Lenguaje::de(p).es_fuente())
        .filter_map(|absoluta| {
            let bytes = std::fs::metadata(&absoluta).ok()?.len();
            let rel = absoluta.strip_prefix(&base).unwrap_or(&absoluta).to_string_lossy().replace('\\', "/");
            Some(Descubierto { ruta: rel, absoluta, bytes })
        })
        .collect();
    salida.sort_by(|a, b| a.ruta.cmp(&b.ruta));
    salida.dedup_by(|a, b| a.ruta == b.ruta);
    salida
}

/// ¿Existe al menos una de estas rutas dentro de `raiz` en disco (aunque no sea fuente)?
///
/// [por que] Si el alcance solo toca Dockerfiles, workflows YAML, TOML o JSON, `filtrar_tocados`
/// devuelve vacío porque el escáner no tiene motor léxico para ellos; distinguir «no hay fuentes»
/// de «la réplica no sincronizó nada» evita falsos rojos de `réplica incompleta`.
pub fn alguna_existe_en_raiz<'a>(raiz: &Path, lineas: impl Iterator<Item = &'a str>) -> bool {
    let base = raiz.canonicalize().unwrap_or_else(|_| raiz.to_path_buf());
    lineas.map(str::trim).filter(|l| !l.is_empty()).any(|l| {
        let pedida = PathBuf::from(l);
        let absoluta = if pedida.is_absolute() { pedida } else { base.join(pedida) };
        absoluta.canonicalize().is_ok_and(|abs| abs.starts_with(&base) && abs.exists())
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_directorios_tecnicos_nunca_entran() {
        assert!(es_tecnico(Path::new("a/node_modules/x.js")));
        assert!(es_tecnico(Path::new("a/target/debug/x.rs")));
        assert!(!es_tecnico(Path::new("src/main.rs")));
    }

    /// Las copias de terceros y el archivo no entran al análisis; el código propio, sí.
    #[test]
    fn las_copias_de_terceros_no_se_analizan() {
        assert!(es_tecnico(Path::new("data/referencias-cli/vscode/src/a.ts")));
        assert!(es_tecnico(Path::new(".quality-tools/sentinel/src/a.ts")));
        assert!(es_tecnico(Path::new("_archivo/viejo/a.rs")));
        assert!(!es_tecnico(Path::new("src/archivo/a.rs")));
        assert!(!es_tecnico(Path::new("data/pagos.json")));
    }

    #[test]
    fn reconoce_lockfiles_y_minificados() {
        assert!(es_tecnico(Path::new("Cargo.lock")));
        assert!(es_tecnico(Path::new("web/app.min.js")));
    }

    /// Árbol temporal con `src/a.rs`, `.archivado/viejo.rs` y `.archivado/nota.ts`.
    fn arbol(nombre: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("sentinela-desc-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("src")).ok();
        std::fs::create_dir_all(base.join(".archivado")).ok();
        std::fs::write(base.join("src/a.rs"), "fn a() {}\n").ok();
        std::fs::write(base.join(".archivado/viejo.rs"), "fn v() {}\n").ok();
        std::fs::write(base.join(".archivado/nota.ts"), "export const x = 1;\n").ok();
        base
    }

    fn rutas(base: &Path) -> Vec<String> {
        descubrir(base).into_iter().map(|d| d.ruta).collect()
    }

    #[test]
    fn subcarpeta_con_ignore_vacio_se_ignora_entera() {
        let base = arbol("vacio");
        std::fs::write(base.join(".archivado").join(ARCHIVO_IGNORAR), "").ok();
        let encontradas = rutas(&base);
        assert!(encontradas.contains(&"src/a.rs".to_owned()), "{encontradas:?}");
        assert!(encontradas.iter().all(|r| !r.starts_with(".archivado/")), "{encontradas:?}");
        let tocadas = filtrar_tocados(&base, [".archivado/viejo.rs".to_owned()].into_iter());
        assert!(tocadas.is_empty(), "filtrar_tocados debe aplicar la misma exclusión");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn subcarpeta_con_solo_comentarios_se_ignora_entera() {
        let base = arbol("comentarios");
        std::fs::write(base.join(".archivado").join(ARCHIVO_IGNORAR), "# copia vieja\n\n").ok();
        assert!(rutas(&base).iter().all(|r| !r.starts_with(".archivado/")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn subcarpeta_con_patrones_manda_el_patron() {
        let base = arbol("patrones");
        std::fs::write(base.join(".archivado").join(ARCHIVO_IGNORAR), "*.rs\n").ok();
        let encontradas = rutas(&base);
        assert!(!encontradas.contains(&".archivado/viejo.rs".to_owned()), "{encontradas:?}");
        assert!(encontradas.contains(&".archivado/nota.ts".to_owned()), "{encontradas:?}");
        let tocadas = filtrar_tocados(&base, [".archivado/viejo.rs".to_owned()].into_iter());
        assert!(tocadas.is_empty(), "el patrón también filtra en filtrar_tocados");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn raiz_con_patrones_excluye_carpetas() {
        let base = arbol("raiz-patrones");
        std::fs::write(base.join(ARCHIVO_IGNORAR), ".archivado/\n").ok();
        let encontradas = rutas(&base);
        assert!(encontradas.contains(&"src/a.rs".to_owned()), "{encontradas:?}");
        assert!(!encontradas.iter().any(|r| r.starts_with(".archivado/")), "{encontradas:?}");
        let tocadas = filtrar_tocados(&base, [".archivado/viejo.rs".to_owned()].into_iter());
        assert!(tocadas.is_empty(), "la raíz con patrones también filtra tocados");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn raiz_vacia_no_ignora_el_proyecto() {
        let base = arbol("raiz-vacia");
        std::fs::write(base.join(ARCHIVO_IGNORAR), "# aún sin exclusiones\n").ok();
        let encontradas = rutas(&base);
        assert!(encontradas.contains(&"src/a.rs".to_owned()), "{encontradas:?}");
        assert!(encontradas.contains(&".archivado/viejo.rs".to_owned()), "{encontradas:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rutas_no_fuente_en_disco_se_distinguen_de_replica_vacia() {
        let base = arbol("no-fuente");
        std::fs::write(base.join("Dockerfile.rust"), "FROM rust:bookworm\n").ok();
        let tocadas = filtrar_tocados(&base, ["Dockerfile.rust".to_owned()].into_iter());
        assert!(tocadas.is_empty(), "Dockerfile no tiene motor léxico");
        assert!(alguna_existe_en_raiz(&base, ["Dockerfile.rust"].into_iter()));
        assert!(!alguna_existe_en_raiz(&base, ["no-existe.yml"].into_iter()));
        let _ = std::fs::remove_dir_all(&base);
    }
}
