/*! [V65] Pistas de recuperación para tools de archivo (`edit-mismatch` /
 * `missing-path`, patrón SG-200 P2): si `file_patch` no encuentra el fragmento
 * o la ruta pedida no existe, el error devuelve contexto real y acotado
 * (≤ 2 KiB) para que el modelo corrija en la misma llamada en vez de gastar
 * una relectura o un segundo intento a ciegas. */

use std::path::{Component, Path, PathBuf};

use crate::error::Error;
use crate::sandbox::{FileSystemPolicy, SandboxArchivos};

/// Tope de cada pista: cabe en un resultado de tool sin arrastrar KB de ruido.
const MAX_PISTA_BYTES: usize = 2048;
/// Rutas hermanas que se listan como máximo.
const MAX_RUTAS: usize = 8;
/// Líneas de contexto a cada lado de la mejor coincidencia de un parche.
const VENTANA: usize = 3;
/// Puntaje mínimo para considerar que una línea se parece al fragmento buscado.
const MIN_PAREJA_LINEA: u32 = 6;

/// [V65] Envuelve un `NoEncontrado` de lectura con rutas hermanas reales.
pub fn con_rutas(sandbox: &SandboxArchivos, ruta: &str, error: Error) -> Error {
    match error {
        Error::NoEncontrado(mensaje) => match sugerir_rutas(sandbox, ruta) {
            Some(pista) => Error::NoEncontrado(format!("{mensaje}. {pista}")),
            None => Error::NoEncontrado(mensaje),
        },
        otro => otro,
    }
}

/// [V65] Mensaje de `file_patch` sin coincidencias, con la ventana real más parecida.
pub fn patch_sin_coincidencia(ruta: &str, original: &str, buscar: &str) -> String {
    let base = format!("No se encontró '{buscar}' en '{ruta}'");
    match pista_patch(original, buscar) {
        Some(pista) => format!("{base}. {pista}"),
        None => base,
    }
}

/// [V65] Mensaje de `file_patch` ambiguo, con las líneas donde aparece el fragmento.
pub fn patch_ambiguo(ruta: &str, original: &str, buscar: &str, ocurrencias: usize) -> String {
    let base = format!(
        "'{buscar}' aparece {ocurrencias} veces en '{ruta}'; usa file_write o un patrón más específico"
    );
    let lineas = lineas_de_coincidencia(original, buscar, 10);
    if lineas.is_empty() {
        return base;
    }
    let lista = lineas.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
    format!("{base}. Pista: aparece en las líneas {lista}; amplía el fragmento con contexto único")
}

/// Líneas (1-based) donde aparece `buscar`, acotadas a `tope` entradas.
fn lineas_de_coincidencia(original: &str, buscar: &str, tope: usize) -> Vec<usize> {
    if buscar.is_empty() {
        return Vec::new();
    }
    let mut lineas = Vec::new();
    for (pos, _) in original.match_indices(buscar).take(tope) {
        let linea = original[..pos].matches('\n').count() + 1;
        if lineas.last() != Some(&linea) {
            lineas.push(linea);
        }
    }
    lineas
}

/// Ventana numerada (≤ `MAX_PISTA_BYTES`) alrededor de la línea más parecida a la
/// primera línea no vacía de `buscar`.
fn pista_patch(original: &str, buscar: &str) -> Option<String> {
    let lineas: Vec<&str> = original.lines().collect();
    let aguja = buscar.lines().map(str::trim).find(|linea| !linea.is_empty())?;
    let mut mejor: Option<(u32, usize)> = None;
    for (i, linea) in lineas.iter().enumerate() {
        let puntaje = parecido_linea(aguja, linea.trim());
        if puntaje >= MIN_PAREJA_LINEA && mejor.is_none_or(|(actual, _)| puntaje > actual) {
            mejor = Some((puntaje, i));
        }
    }
    let (_, indice) = mejor?;
    let alto = (indice + buscar.lines().count().max(1) + VENTANA).min(lineas.len());
    let bajo = indice.saturating_sub(VENTANA);
    let mut texto = format!(
        "Pista: el fragmento más parecido está en las líneas {}-{} (revisa espacios/indentación):\n",
        bajo + 1,
        alto
    );
    for (n, linea) in lineas[bajo..alto].iter().enumerate() {
        texto.push_str(&format!("{:>4}| {}\n", bajo + n + 1, linea));
    }
    Some(acotar(texto))
}

/// Parecido entre dos líneas: coincidencia exacta, contención, tokens compartidos
/// y prefijo común. `0` = sin relación apreciable.
fn parecido_linea(aguja: &str, linea: &str) -> u32 {
    if aguja.is_empty() || linea.is_empty() {
        return 0;
    }
    if linea == aguja {
        return 1000;
    }
    let mut puntaje = 0u32;
    if linea.contains(aguja) || aguja.contains(linea) {
        puntaje += 200;
    }
    let tokens = |texto: &str| -> Vec<String> {
        texto
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (ta, tb) = (tokens(aguja), tokens(linea));
    let comunes = ta.iter().filter(|t| tb.contains(t)).count() as u32;
    puntaje += comunes * 10;
    let prefijo = aguja.chars().zip(linea.chars()).take_while(|(a, b)| a == b).count() as u32;
    puntaje + prefijo
}

/// ¿Ruta relativa limpia (solo componentes normales, sin raíz ni `..`)?
fn ruta_relativa_limpia(ruta: &Path) -> bool {
    !ruta.is_absolute() && ruta.components().all(|c| matches!(c, Component::Normal(_)))
}

/// Rutas reales hermanas de la pedida (o del ancestro existente más cercano),
/// ordenadas por parecido y acotadas a `MAX_RUTAS`.
fn sugerir_rutas(sandbox: &SandboxArchivos, ruta: &str) -> Option<String> {
    let normalizada = ruta.replace('\\', "/");
    let pedido = Path::new(&normalizada);
    if !ruta_relativa_limpia(pedido) {
        return None;
    }
    let nombre = pedido.file_name()?.to_string_lossy().to_string();
    let mut dir: PathBuf = pedido.parent().map(Path::to_path_buf).unwrap_or_default();
    let base = sandbox.raiz();
    // El directorio se canonicaliza en cada intento y se comprueba que sigue dentro del
    // workspace antes de listar (el sandbox no debe filtrar nombres de fuera).
    let mut canonico = std::fs::canonicalize(base.join(&dir)).ok();
    while canonico.as_ref().is_none_or(|p| !p.is_dir()) {
        if !dir.pop() {
            return None;
        }
        canonico = std::fs::canonicalize(base.join(&dir)).ok();
    }
    let canonico = canonico?;
    if !canonico.starts_with(base) {
        return None;
    }
    let relativo_dir = canonico.strip_prefix(base).ok()?.to_string_lossy().replace('\\', "/");
    let mut candidatas: Vec<(u32, String)> = Vec::new();
    for entrada in std::fs::read_dir(&canonico).ok()?.flatten() {
        let real = entrada.file_name().to_string_lossy().to_string();
        if FileSystemPolicy::es_excluido(&real) || sandbox.es_secreto(&real) {
            continue;
        }
        let relativa = if relativo_dir.is_empty() {
            real.clone()
        } else {
            format!("{relativo_dir}/{real}")
        };
        candidatas.push((parecido_nombre(&nombre, &real), relativa));
    }
    if candidatas.is_empty() {
        return None;
    }
    candidatas.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let lista = candidatas
        .iter()
        .take(MAX_RUTAS)
        .map(|(_, r)| r.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let donde = if relativo_dir.is_empty() {
        "la raíz".to_owned()
    } else {
        format!("'{relativo_dir}'")
    };
    Some(acotar(format!(
        "Pista: la ruta no existe; en {donde} hay: {lista}. Corrige la ruta y reintenta"
    )))
}

/// Parecido entre el nombre pedido y el real (0 = sin relación).
fn parecido_nombre(pedido: &str, real: &str) -> u32 {
    let (a, b) = (pedido.to_ascii_lowercase(), real.to_ascii_lowercase());
    if a == b {
        return 1000;
    }
    let extension = |s: &str| Path::new(s).extension().map(|e| e.to_string_lossy().into_owned());
    let mut puntaje = 0u32;
    if extension(&a).is_some() && extension(&a) == extension(&b) {
        puntaje += 3;
    }
    if a.contains(&b) || b.contains(&a) {
        puntaje += 20;
    }
    let trozos = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|t| t.len() >= 3)
            .map(str::to_owned)
            .collect()
    };
    let (ta, tb) = (trozos(&a), trozos(&b));
    puntaje += ta.iter().filter(|t| tb.contains(t)).count() as u32 * 15;
    let prefijo = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count() as u32;
    puntaje + prefijo * 4
}

/// Recorta a `MAX_PISTA_BYTES` por límite de carácter (nunca parte un UTF-8).
fn acotar(mut texto: String) -> String {
    if texto.len() <= MAX_PISTA_BYTES {
        return texto;
    }
    let mut corte = MAX_PISTA_BYTES;
    while !texto.is_char_boundary(corte) {
        corte -= 1;
    }
    texto.truncate(corte);
    texto.push_str("\n[recortado]");
    texto
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn v65_patch_ausente_muestra_la_ventana_mas_parecida() {
        let original = "fn uno() { 1 }\nfn dos() -> i32 { 2 }\nfn tres() { 3 }\n";
        let mensaje = patch_sin_coincidencia("src/a.rs", original, "fn dos() -> i32 { 9 }");
        assert!(mensaje.contains("No se encontró"), "{mensaje}");
        assert!(mensaje.contains("líneas 1-3"), "{mensaje}");
        assert!(mensaje.contains("   2| fn dos() -> i32 { 2 }"), "{mensaje}");
        // Sin ninguna línea parecida, el mensaje queda escueto.
        let limpio = patch_sin_coincidencia("src/a.rs", "zzzz\n", "fantasma");
        assert_eq!(limpio, "No se encontró 'fantasma' en 'src/a.rs'");
    }

    #[test]
    fn v65_patch_ambiguo_lista_las_lineas() {
        let original = "uno x\ndos\ntres x\n";
        let mensaje = patch_ambiguo("a.txt", original, "x", 2);
        assert!(mensaje.contains("2 veces"), "{mensaje}");
        assert!(mensaje.contains("líneas 1, 3"), "{mensaje}");
    }

    #[test]
    fn v65_ruta_ausente_sugiere_hermanas_reales() {
        let dir = std::env::temp_dir().join(format!(
            "gh-v65-pistas-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(dir.join("src/utilidades")).expect("tmp");
        std::fs::write(dir.join("src/utilidades/helpers_archivo.rs"), "").expect("write");
        std::fs::write(dir.join("src/utilidades/util.rs"), "").expect("write");
        std::fs::write(dir.join("src/utilidades/.env"), "").expect("write");
        let sandbox = SandboxArchivos::nuevo(&dir).expect("sandbox");
        let error = con_rutas(
            &sandbox,
            "src/utilidades/helpers.rs",
            Error::NoEncontrado("No se pudo leer: falta".into()),
        );
        let mensaje = error.to_string();
        assert!(mensaje.contains("helpers_archivo.rs"), "{mensaje}");
        assert!(mensaje.contains("util.rs"), "{mensaje}");
        assert!(!mensaje.contains(".env"), "no debe listar secretos: {mensaje}");
        // Un ancestro inexistente sube hasta el directorio real más cercano.
        let error = con_rutas(
            &sandbox,
            "src/no_existe/x.rs",
            Error::NoEncontrado("No se pudo leer: falta".into()),
        );
        assert!(error.to_string().contains("src/utilidades"), "{error}");
        // Una ruta con `..` no lista nada fuera del workspace.
        let error = con_rutas(
            &sandbox,
            "../fuera/x.rs",
            Error::NoEncontrado("No se pudo leer: falta".into()),
        );
        assert!(!error.to_string().contains("Pista:"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
