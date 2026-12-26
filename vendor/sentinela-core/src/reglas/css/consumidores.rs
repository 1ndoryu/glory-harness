/*! Quién más usa el CSS de la raíz analizada, detectado solo con la configuración del vecino.

[por que] Una base de interfaz compartida define sus clases una vez y las usan los proyectos
hermanos. Analizando solo la base, todas sus clases parecen huérfanas: es un falso positivo de
contexto, no de detección.

[por que sin configuración nueva] Los consumidores ya declaran la dependencia de interfaz en sus
propios manifiestos: el alias y el `include` de `tsconfig.json`, la ruta de `vite.config.*`
(`new URL('../../base/…', import.meta.url)`, alias, `fs.allow`) y el `"file:../base"` de
`package.json`. Se leen esos y nada más.

[por que solo las señales de interfaz] Un hermano puede reutilizar la base en Rust con una interfaz
propia: `Cargo.toml` confirma el parentesco, no que consuma el CSS. Solo cuenta la interfaz.

[por que solo usos de clase] De un consumidor interesa qué clases usa. Sus tokens, estilos en línea
y supresiones son de su árbol: mezclarlos generaría hallazgos sobre la base.

[por que carpetas hermanas] Es el único ámbito que no crece solo: el padre directo de la raíz. Subir
más arriba o barrer el disco convertiría cada chequeo en un recorrido ajeno. */

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::descubrir;
use crate::lenguaje::Lenguaje;
use crate::motor::{es_generado, TAMANO_MAXIMO};
use crate::vista::Vista;

use super::consumo::literales;
use super::indice::Indice;

/// Profundidad donde se busca un manifiesto dentro de un hermano (`interfaz/tsconfig.json`).
pub(super) const PROFUNDIDAD: usize = 3;

/// Carpetas de un hermano que nunca declaran la dependencia de interfaz hacia la base.
pub(super) const SIN_MANIFIESTOS: &[&str] = &["Agente", "_bin", "scripts"];

/// Suma al índice los usos de clase de los hermanos que apuntan a `raiz`; devuelve los avisos.
pub fn sumar(raiz: &Path, indice: &mut Indice) -> Vec<String> {
    let mut avisos = Vec::new();
    let Ok(base) = raiz.canonicalize() else { return avisos };
    let Some(padre) = base.parent() else { return avisos };
    let entradas = match std::fs::read_dir(padre) {
        Ok(e) => e,
        Err(e) => {
            avisos.push(format!("hermanos de {}: no se pudieron listar: {e}", base.display()));
            return avisos;
        }
    };
    // [por que se ordena] El paralelismo de los archivos no garantiza orden; dos pasadas deben
    // coincidir en los avisos.
    let mut hermanos: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    hermanos.sort();
    for hermano in hermanos {
        if !es_hermano_util(&hermano, &base) { continue; }
        if !es_consumidor(&hermano, &base) { continue; }
        sumar_usos(&hermano, indice, &mut avisos);
    }
    avisos
}

/// ¿La entrada del directorio padre es un proyecto que puede consumir la base?
fn es_hermano_util(hermano: &Path, base: &Path) -> bool {
    let nombre = hermano.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if nombre.is_empty() || nombre.starts_with('.') || SIN_MANIFIESTOS.contains(&nombre) { return false; }
    if !hermano.is_dir() { return false; }
    hermano.canonicalize().is_ok_and(|c| c != base)
}

/// ¿Algún manifiesto o configuración de código de `hermano` apunta dentro de `base`?
pub fn es_consumidor(hermano: &Path, base: &Path) -> bool {
    manifiestos(hermano).into_iter().any(|manifiesto| apunta_a_la_base(&manifiesto, base))
}

/// ¿El manifiesto declara una ruta relativa que resuelve dentro de `base`?
fn apunta_a_la_base(manifiesto: &Path, base: &Path) -> bool {
    let Ok(texto) = std::fs::read_to_string(manifiesto) else { return false };
    // Pre-filtro: toda ruta relativa desde un hermano hacia la base lleva `..`.
    if !texto.contains("..") { return false; }
    let Some(dir) = manifiesto.parent() else { return false };
    literales_de(manifiesto).iter().any(|c| resuelve_dentro(dir, c, base))
}

/// Las rutas declaradas en un manifiesto, según su tipo: `tsconfig`, `vite.config.*` o `package.json`.
///
/// [por que aquí y no en `proveedores`] La dirección inversa lee los mismos manifiestos del árbol;
/// una sola tabla de qué es una ruta declarada evita que las dos direcciones discrepen.
pub(super) fn literales_de(manifiesto: &Path) -> Vec<String> {
    let Ok(texto) = std::fs::read_to_string(manifiesto) else { return Vec::new() };
    let nombre = manifiesto.file_name().and_then(|n| n.to_str()).unwrap_or("");
    if nombre.starts_with("tsconfig") {
        cadenas_tsconfig(&texto)
    } else if nombre.starts_with("vite.config.") {
        cadenas_vite(&texto, manifiesto)
    } else {
        dependencias_locales(&texto)
    }
}

/// ¿La ruta relativa `literal`, declarada en `dir`, resuelve dentro de `base`?
///
/// La invariante es estricta: el candidato resuelto debe estar dentro de la base, nunca al revés.
/// Así un `fs.allow: ['..']` de un proyecto raíz resuelve a la carpeta padre y no empareja a nadie.
fn resuelve_dentro(dir: &Path, literal: &str, base: &Path) -> bool {
    let limpio = literal.trim().trim_start_matches("file:");
    // El sufijo glob (`/*`, `*`) no es una carpeta: se quita antes de resolver.
    let limpio = limpio.strip_suffix("/*").or_else(|| limpio.strip_suffix('*')).unwrap_or(limpio);
    // Solo una ruta relativa puede llevar a un hermano: un paquete npm o una URL, no.
    if !limpio.starts_with('.') { return false; }
    let Ok(canonico) = dir.join(limpio).canonicalize() else { return false };
    canonico.starts_with(base)
}

/// Manifiestos y configuración de código de `hermano`, con profundidad acotada y ordenados.
pub(super) fn manifiestos(hermano: &Path) -> Vec<PathBuf> {
    let mut salida = Vec::new();
    recorrer(hermano, 0, &mut salida);
    salida.sort();
    salida
}

fn recorrer(dir: &Path, nivel: usize, salida: &mut Vec<PathBuf>) {
    if nivel > PROFUNDIDAD { return; }
    let Ok(entradas) = std::fs::read_dir(dir) else { return };
    let mut rutas: Vec<PathBuf> = entradas.flatten().map(|e| e.path()).collect();
    rutas.sort();
    for ruta in rutas {
        let nombre = ruta.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if ruta.is_dir() {
            if nombre.starts_with('.') || SIN_MANIFIESTOS.contains(&nombre) { continue; }
            if descubrir::es_tecnico(&ruta) { continue; }
            recorrer(&ruta, nivel + 1, salida);
        } else if es_manifiesto(nombre) && !descubrir::es_tecnico(&ruta) {
            salida.push(ruta);
        }
    }
}

fn es_manifiesto(nombre: &str) -> bool {
    if nombre == "package.json" { return true; }
    if nombre.starts_with("tsconfig") && nombre.ends_with(".json") { return true; }
    nombre.starts_with("vite.config.")
        && matches!(nombre.rsplit_once('.').map(|(_, e)| e), Some("ts" | "js" | "mts" | "mjs" | "cts" | "cjs"))
}

/// Rutas de un `tsconfig.json`: valores de `compilerOptions.paths` y del `include`.
///
/// El archivo real lleva comentarios y comas finales (JSONC). Si aun así no es JSON válido, se
/// leen las cadenas tal cual: una ruta de más nunca inventa un consumidor, solo lo busca.
fn cadenas_tsconfig(texto: &str) -> Vec<String> {
    let limpio = limpiar_jsonc(texto);
    let Ok(valor) = serde_json::from_str::<Value>(&limpio) else {
        return texto.lines().flat_map(literales).map(str::to_owned).collect();
    };
    let mut salida = Vec::new();
    if let Some(paths) = valor.pointer("/compilerOptions/paths").and_then(Value::as_object) {
        for destino in paths.values() { recoger_cadenas(destino, &mut salida); }
    }
    if let Some(include) = valor.get("include") { recoger_cadenas(include, &mut salida); }
    salida
}

/// Todas las cadenas de un valor JSON (una cadena, una lista o los valores de un objeto).
fn recoger_cadenas(valor: &Value, salida: &mut Vec<String>) {
    match valor {
        Value::String(s) => salida.push(s.clone()),
        Value::Array(items) => items.iter().for_each(|i| recoger_cadenas(i, salida)),
        Value::Object(mapa) => mapa.values().for_each(|v| recoger_cadenas(v, salida)),
        _ => {}
    }
}

/// Literales de un `vite.config.*`, leídos de la vista sin comentarios.
///
/// El alias suele pasar por una variable (`const base = …`), así que se miran todas las cadenas de
/// la línea y no solo las que siguen a `alias:`.
fn cadenas_vite(texto: &str, manifiesto: &Path) -> Vec<String> {
    let vista = Vista::nueva(Lenguaje::de(manifiesto), texto.to_owned());
    vista.con_cadenas.lines().flat_map(literales).map(str::to_owned).collect()
}

/// Dependencias locales de un `package.json`: `"file:../base"`.
fn dependencias_locales(texto: &str) -> Vec<String> {
    let Ok(valor) = serde_json::from_str::<Value>(texto) else { return Vec::new() };
    let mut salida = Vec::new();
    for clave in ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"] {
        let Some(deps) = valor.get(clave).and_then(Value::as_object) else { continue };
        for version in deps.values().filter_map(Value::as_str) {
            if version.starts_with("file:") { salida.push(version.to_owned()); }
        }
    }
    salida
}

/// Quita comentarios y comas finales para que un `tsconfig.json` real sea JSON válido.
fn limpiar_jsonc(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut chars = texto.chars().peekable();
    let mut en_cadena = false;
    let mut escape = false;
    while let Some(c) = chars.next() {
        if en_cadena {
            salida.push(c);
            if escape { escape = false; }
            else if c == '\\' { escape = true; }
            else if c == '"' { en_cadena = false; }
            continue;
        }
        match c {
            '"' => { en_cadena = true; salida.push(c); }
            '/' if chars.peek() == Some(&'/') => { for n in chars.by_ref() { if n == '\n' { salida.push('\n'); break; } } }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                while let Some(n) = chars.next() { if n == '*' && chars.peek() == Some(&'/') { chars.next(); break; } }
            }
            _ => salida.push(c),
        }
    }
    quitar_comas_finales(&salida)
}

/// `,` justo antes de `}` o `]` no es JSON válido.
///
/// `pendiente` guarda la posición de la última coma vista; solo se retira si lo siguiente que no
/// es espacio es un cierre. Cualquier otro carácter la confirma como separador de verdad.
fn quitar_comas_finales(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    let mut en_cadena = false;
    let mut escape = false;
    let mut pendiente: Option<usize> = None;
    for c in texto.chars() {
        if en_cadena {
            salida.push(c);
            if escape { escape = false; }
            else if c == '\\' { escape = true; }
            else if c == '"' { en_cadena = false; }
            continue;
        }
        match c {
            '"' => { pendiente = None; en_cadena = true; salida.push(c); }
            ',' => { pendiente = Some(salida.len()); salida.push(c); }
            '}' | ']' => {
                if let Some(pos) = pendiente.take() { salida.remove(pos); }
                salida.push(c);
            }
            ' ' | '\t' | '\r' | '\n' => salida.push(c),
            _ => { pendiente = None; salida.push(c); }
        }
    }
    salida
}

/// Suma los usos de clase de las fuentes de un consumidor detectado.
fn sumar_usos(hermano: &Path, indice: &mut Indice, avisos: &mut Vec<String>) {
    for archivo in descubrir::descubrir(hermano) {
        if !matches!(Lenguaje::de(Path::new(&archivo.ruta)), Lenguaje::Ts | Lenguaje::Js) { continue; }
        if archivo.bytes > TAMANO_MAXIMO { continue; }
        let texto = match std::fs::read_to_string(&archivo.absoluta) {
            Ok(t) => t,
            Err(e) => {
                avisos.push(format!("{}: consumidor de la base, no se pudo leer: {e}", archivo.absoluta.display()));
                continue;
            }
        };
        if es_generado(&texto) { continue; }
        let vista = Vista::nueva(Lenguaje::de(&archivo.absoluta), texto);
        indice.sumar_usos_clase(&vista.con_cadenas);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Árbol temporal con `base/` y los hermanos que pida la prueba; devuelve el padre.
    fn arbol(nombre: &str, hermanos: &[(&str, &str, &str)]) -> PathBuf {
        let padre = std::env::temp_dir().join(format!("sentinela-consumidores-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&padre);
        std::fs::create_dir_all(padre.join("base/interfaz/src")).ok();
        for (dir, archivo, contenido) in hermanos {
            let ruta = padre.join(dir).join(archivo);
            if let Some(p) = ruta.parent() { std::fs::create_dir_all(p).ok(); }
            std::fs::write(ruta, contenido).ok();
        }
        padre
    }

    fn consumidor(padre: &Path, hermano: &str) -> bool {
        let base = padre.join("base").canonicalize().unwrap_or_default();
        es_consumidor(&padre.join(hermano), &base)
    }

    #[test]
    fn el_alias_del_tsconfig_con_glob_y_comentarios_detecta_al_consumidor() {
        let padre = arbol("tsconfig", &[("h", "interfaz/tsconfig.json",
            "{\n  // alias de la base\n  \"compilerOptions\": {\n    \"paths\": { \"@base/*\": [\"../../base/interfaz/src/*\"], },\n  },\n}\n")]);
        assert!(consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    #[test]
    fn el_include_del_tsconfig_tambien_cuenta() {
        let padre = arbol("include", &[("h", "tsconfig.json",
            "{ \"include\": [\"../base/interfaz/src\"] }\n")]);
        assert!(consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    #[test]
    fn la_ruta_de_vite_config_detecta_al_consumidor() {
        let padre = arbol("vite", &[("h", "interfaz/vite.config.ts",
            "const base = new URL('../../base/interfaz/src', import.meta.url);\nexport default { server: { fs: { allow: ['..', '../../base'] } } };\n")]);
        assert!(consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    /// Un `fs.allow: ['..']` de un proyecto raíz resuelve al padre, no a la base: no tapa nada.
    #[test]
    fn una_ruta_al_padre_comun_no_convierte_al_hermano_en_consumidor() {
        let padre = arbol("padre", &[("h", "vite.config.ts",
            "export default { server: { fs: { allow: ['..'] } } };\n")]);
        assert!(!consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    #[test]
    fn la_dependencia_local_del_package_json_detecta_al_consumidor() {
        let padre = arbol("paquete", &[("h", "package.json",
            "{ \"dependencies\": { \"plugin-base\": \"file:../base\" } }\n")]);
        assert!(consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    #[test]
    fn un_hermano_sin_manifiestos_no_es_consumidor() {
        let padre = arbol("ajeno", &[("h", "src/uso.tsx", "export const A = () => <div className=\"boton\" />;\n")]);
        assert!(!consumidor(&padre, "h"));
        let _ = std::fs::remove_dir_all(&padre);
    }

    /// Un consumidor aporta solo usos de clase: ni estilos en línea ni tokens de la base.
    #[test]
    fn del_consumidor_solo_se_suman_los_usos_de_clase() {
        let padre = arbol("usos", &[
            ("h", "interfaz/tsconfig.json", "{ \"include\": [\"../../base/interfaz/src\"] }\n"),
            ("h", "interfaz/src/uso.tsx",
             "export const A = () => <div className=\"boton\"><b style={{ color: 'red' }} /></div>;\n// className=\"comentado\"\nexport const C = () => <i className={`banda banda--${x}`} />;\n"),
        ]);
        let base = padre.join("base").canonicalize().unwrap_or_default();
        let mut indice = Indice::default();
        let avisos = sumar(&base, &mut indice);
        assert!(avisos.is_empty(), "{avisos:?}");
        assert!(indice.usadas.contains("boton"), "{:?}", indice.usadas);
        // Un uso comentado no calla una clase huérfana.
        assert!(!indice.usadas.contains("comentado"), "{:?}", indice.usadas);
        assert!(indice.prefijos.contains("banda--"), "{:?}", indice.prefijos);
        // El estilo en línea del consumidor no se indexa contra la base.
        assert!(indice.inline.is_empty(), "{:?}", indice.inline.len());
        assert!(indice.tokens.is_empty(), "{:?}", indice.tokens.len());
        let _ = std::fs::remove_dir_all(&padre);
    }

    #[test]
    fn el_jsonc_admite_comentarios_y_comas_finales() {
        let limpio = limpiar_jsonc("{\n  // c\n  \"a\": [1, 2,],\n  /* fin */\n}\n");
        assert!(serde_json::from_str::<Value>(&limpio).is_ok(), "{limpio}");
        // Una coma dentro de una cadena no se toca.
        let limpio = limpiar_jsonc("{ \"a\": \"x,}\" }\n");
        assert_eq!(serde_json::from_str::<Value>(&limpio).ok().and_then(|v| v["a"].as_str().map(str::to_owned)),
            Some("x,}".to_owned()));
    }
}
