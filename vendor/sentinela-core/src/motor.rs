/*! Motor: descubre, pre-procesa y analiza en paralelo con `rayon`.

[por que `rayon` por archivo] Cada archivo es independiente: el pre-procesado y las ~30 reglas de
un archivo no comparten estado. Paralelizar por archivo reparte mejor que por regla (una `Vista`
se calcula una vez) y el resultado se ordena al final para que dos pasadas coincidan.

Un archivo que no se puede leer no se calla: va a `avisos` y el llamador decide si es fatal. */

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use rayon::prelude::*;

use crate::descubrir::{self, Descubierto};
use crate::excepciones;
use crate::hallazgo::{self, Hallazgo};
use crate::lenguaje::Lenguaje;
use crate::reglas;
use crate::vista::Vista;

/// Más allá de este tamaño no se analiza: un bundle pegado en `src/` no es código a revisar.
pub const TAMANO_MAXIMO: u64 = 2 * 1024 * 1024;

/// Por debajo de esto, repetir un helper de tres líneas es más legible que importarlo.
pub const LINEAS_PARA_DUPLICADO: u32 = 20;

#[derive(Default)]
pub struct Resultado {
    pub hallazgos: Vec<Hallazgo>,
    pub avisos: Vec<String>,
    /// `rs=… ts=… js=… css=…`; siempre se imprime.
    pub escaneados: String,
    pub archivos: u64,
    pub bytes: u64,
    /// Cuerpos de función de 20+ líneas, para las reglas que miran el árbol entero.
    pub(crate) cuerpos: Vec<(String, usize, String)>,
    /// Hallazgos callados por `sentinela.toml`; se informan para que la deuda sea visible.
    pub callados: usize,
    /// Rutas con cabecera de generado; no cuentan como archivos de una carpeta.
    generados: Vec<String>,
    /// Parte de cada archivo para el índice CSS; se funde al final, cuando ya hay árbol entero.
    pub indice: reglas::css::indice::Indice,
    /// Hechos UI por archivo .tsx/.jsx, para las reglas de primitivas de árbol (SG-54).
    pub ui: Vec<reglas::ui::indice::ArchivoUi>,
}

/// Analiza los archivos indicados (o todo lo que hay bajo `raiz`).
///
/// `completa`: la lista abarca todo lo descubierto del árbol (`--all`, `check --todos`,
/// `analizar_arbol`). En una pasada parcial las reglas de árbol que recorren el árbol por su
/// cuenta (`higiene-cargo`) solo miran lo tocado: los manifiestos no son fuente y recorrerlos
/// enteros reportaba deuda heredada en cada `check` de un cambio que no los toca.
pub fn correr(raiz: &Path, archivos: Vec<Descubierto>, completa: bool) -> Resultado {
    let rutas: Vec<String> = archivos.iter().map(|a| a.ruta.clone()).collect();
    let avisos = std::sync::Mutex::new(Vec::new());
    let bytes = AtomicU64::new(0);

    // SG-118: modulos declarados `#[cfg(test)] mod X;` por su padre son prueba aunque el nombre no lo diga.
    let modulos_test = modulos_test_declarados(&archivos);
    let mut resultado: Resultado = archivos
        .par_iter()
        .map(|archivo| analizar_uno(raiz, archivo, &avisos, &bytes, &modulos_test))
        .reduce(Resultado::default, fusionar);

    // [por que completar el índice CSS] Los tokens viven en un archivo que el cambio no toca:
    // analizar solo `boton.css` marcaría `var(--azul)` como indefinida aunque `tokens.css` la
    // declare, y `boton` como huérfana aunque un `.tsx` la use. El índice se completa con el
    // árbol y los hallazgos se filtran a lo tocado.
    completar_arbol(raiz, &rutas, completa, &mut resultado);
    // [por que los hermanos] Cuando el CSS analizado es una base compartida, sus clases se usan en
    // proyectos vecinos que ya declaran la dependencia de interfaz en su configuración. Sin ellos
    // todas las clases de la base parecen huérfanas. Solo se suma lo que usan: nada de su árbol.
    // La dirección inversa: un producto declara su base en su propia configuración y hereda de ella
    // tokens y clases. Sin leerla, `var(--tinta)` de un producto parecía indefinido.
    let propias = !resultado.indice.clases.is_empty();
    if propias {
        let avisos = reglas::css::consumidores::sumar(raiz, &mut resultado.indice);
        resultado.avisos.extend(avisos);
    }
    // [por que aunque no haya var()] Un CSS nuevo con un literal (#111) y sin ningún var() no
    // cargaba los tokens de su base hermana: la regla de valores callaba entera justo en el caso
    // que debía hablar. Con cualquier .css tocado, la base se suma siempre (SG-54, Fase 0).
    if rutas.iter().any(|r| r.ends_with(".css")) {
        let avisos = reglas::css::proveedores::sumar(raiz, &mut resultado.indice);
        resultado.avisos.extend(avisos);
    }
    // Las excepciones se cargan aquí: la sección [ui] alimenta a las reglas de primitivas y
    // la aplicación sigue siendo la de después de agregar (mismo orden de avisos al final).
    let excepciones = excepciones::Excepciones::cargar(raiz);
    resultado.avisos.extend(excepciones.avisos.iter().cloned());
    let hay_tsx = rutas.iter().any(|r| reglas::ui::es_tsx(r));
    if hay_tsx || completa {
        let dueno_externo = reglas::ui::duenos_externos(raiz, &resultado.ui);
        let dueno_interno = reglas::ui::duenos_internos(&resultado.ui);
        let ajuste = reglas::ui::AjusteUi {
            excluir: excepciones.ui_excluir.clone(),
            omitir: excepciones.ui_omitir.clone(),
        };
        let mut ui_h = reglas::ui::primitiva_cruda::hallazgos(
            &resultado.ui, &dueno_externo, &dueno_interno, &ajuste);
        ui_h.extend(reglas::ui::primitiva_duplicada::hallazgos(&resultado.ui, &dueno_externo));
        // Como el CSS: en pasada parcial solo se reclama lo tocado; la deuda heredada se ve
        // del archivo dueño al editarlo, no al tocar otra cosa (SG-54, Fase 2).
        ui_h.retain(|h| rutas.contains(&h.ruta));
        resultado.hallazgos.extend(ui_h);
    }
    let mut css = reglas::css(&resultado.indice);
    // Lo que la base declara se indexa desde su ruta real: sus hallazgos no son de este árbol.
    // En una pasada parcial esto además deja solo lo tocado, como antes.
    css.retain(|h| rutas.contains(&h.ruta));
    resultado.hallazgos.extend(css);
    // Lo generado no es código editable: no suma en el tope de archivos por carpeta.
    let generados: std::collections::HashSet<&str> =
        resultado.generados.iter().map(String::as_str).collect();
    let rutas_analizables: Vec<String> =
        rutas.iter().filter(|r| !generados.contains(r.as_str())).cloned().collect();
    resultado.hallazgos.extend(reglas::agregadas(raiz, &rutas_analizables, completa));
    let cuerpos: Vec<reglas::universal::codigo_duplicado::Cuerpo<'_>> = resultado
        .cuerpos
        .iter()
        .map(|(ruta, linea, texto)| reglas::universal::codigo_duplicado::Cuerpo {
            ruta: ruta.as_str(),
            linea: *linea,
            texto: texto.as_str(),
        })
        .collect();
    resultado.hallazgos.extend(reglas::universal::codigo_duplicado::hallazgos(&cuerpos));

    // Las excepciones con motivo se aplican después de agregar: un archivo callado por
    // `sentinela.toml` tampoco cuenta como copia duplicada frente a otro. Ya se cargaron
    // antes de las reglas UI, que consumen su sección [ui]; aquí solo se aplican.
    resultado.callados = excepciones.aplicar(&mut resultado.hallazgos);
    hallazgo::ordenar(&mut resultado.hallazgos);
    // `extend` y no `=`: una asignación aquí borraba los avisos de `sentinela.toml` que se
    // acaban de añadir, y el agente cerraba con una excepción rechazada sin enterarse.
    resultado.avisos.extend(avisos.into_inner().unwrap_or_default());
    resultado.bytes = bytes.load(Ordering::Relaxed);
    resultado.escaneados = formato_escaneados(&rutas);
    resultado
}

/// Suma al índice lo del árbol que no se analizó; `true` si añadió algún archivo.
///
/// [por que también las fuentes] `css-clase-huerfana` cruza archivos igual que los tokens: la
/// clase se define en el CSS y se usa en un `.tsx` que el cambio no toca. Solo se leen las fuentes
/// cuando el CSS tocado define alguna clase, que es cuando esa regla puede hablar.
/// Completa índice CSS y hechos UI en un solo recorrido del árbol (SG-70 REV-17):
/// antes, `completar_indice` y `completar_ui` hacían cada uno su `descubrir` y releían
/// los `.tsx` que ya habían pasado por el índice.
fn completar_arbol(raiz: &Path, rutas: &[String], completa: bool, resultado: &mut Resultado) {
    let hay_css = rutas.iter().any(|r| r.ends_with(".css"));
    let hay_tsx = rutas.iter().any(|r| reglas::ui::es_tsx(r));
    let necesita_ui = !completa && hay_tsx;
    if !hay_css && !necesita_ui { return; }
    let fuentes_tambien = hay_css && !resultado.indice.clases.is_empty();
    let vistos: std::collections::HashSet<&str> = rutas.iter().map(String::as_str).collect();
    let base = raiz.canonicalize().unwrap_or_else(|_| raiz.to_path_buf());
    for archivo in descubrir::descubrir(raiz) {
        if vistos.contains(archivo.ruta.as_str()) { continue; }
        let lengua = Lenguaje::de(Path::new(&archivo.ruta));
        let es_css = archivo.ruta.ends_with(".css");
        let es_fuente = matches!(lengua, Lenguaje::Ts | Lenguaje::Js);
        let para_indice = hay_css && (es_css || (fuentes_tambien && es_fuente));
        let para_ui = necesita_ui && reglas::ui::es_tsx(&archivo.ruta);
        if !para_indice && !para_ui { continue; }
        if archivo.bytes > TAMANO_MAXIMO { continue; }
        // La ruta viene del disco, pero se resuelve y se comprueba que no salga de la raíz.
        let Ok(absoluta) = base.join(&archivo.ruta).canonicalize() else { continue };
        if !absoluta.starts_with(&base) { continue; }
        let Ok(texto) = std::fs::read_to_string(&absoluta) else { continue };
        if para_indice {
            resultado.indice.sumar(&archivo.ruta, &Vista::nueva(Lenguaje::de(&absoluta), texto.clone()));
        }
        if para_ui && !es_generado(&texto) {
            let vista = Vista::nueva(Lenguaje::de(&absoluta), texto);
            if let Some(hechos) = reglas::ui::indice::extraer(&archivo.ruta, &vista) {
                resultado.ui.push(hechos);
            }
        }
    }
    if fuentes_tambien {
        for archivo in descubrir::descubrir_html(raiz) {
            if archivo.bytes > TAMANO_MAXIMO { continue; }
            let Ok(absoluta) = base.join(&archivo.ruta).canonicalize() else { continue };
            if !absoluta.starts_with(&base) { continue; }
            if let Ok(texto) = std::fs::read_to_string(&absoluta) {
                resultado.indice.sumar_html(&archivo.ruta, &texto);
            }
        }
    }
}

fn analizar_uno(raiz: &Path, archivo: &Descubierto, avisos: &std::sync::Mutex<Vec<String>>, bytes: &AtomicU64, modulos_test: &std::collections::HashSet<String>) -> Resultado {
    let _ = raiz;
    let mut r = Resultado::default();
    if archivo.bytes > TAMANO_MAXIMO {
        if let Ok(mut a) = avisos.lock() {
            a.push(format!("{}: {} MiB, se salta (tope 2 MiB)", archivo.ruta, archivo.bytes / (1024 * 1024)));
        }
        return r;
    }
    let texto = match std::fs::read_to_string(&archivo.absoluta) {
        Ok(t) => t,
        Err(e) => {
            if let Ok(mut a) = avisos.lock() {
                a.push(format!("{}: no se pudo leer: {e}", archivo.ruta));
            }
            return r;
        }
    };
    // Código generado: nadie lo edita a mano, así que sus hallazgos no se pueden arreglar aquí.
    if es_generado(&texto) {
        if let Ok(mut a) = avisos.lock() {
            a.push(format!("{}: generado, se salta", archivo.ruta));
        }
        r.generados.push(archivo.ruta.clone());
        return r;
    }
    bytes.fetch_add(texto.len() as u64, Ordering::Relaxed);
    analizar_texto(&archivo.ruta, texto, modulos_test)
}

/// Analiza un texto ya leído: reglas por archivo, índice y cuerpos para las reglas de árbol.
pub(crate) fn analizar_texto(ruta: &str, texto: String, modulos_test: &std::collections::HashSet<String>) -> Resultado {
    let mut r = Resultado::default();
    let mut vista = Vista::nueva(Lenguaje::de(Path::new(ruta)), texto);
    if modulos_test.contains(ruta) { vista.marcar_test(); }
    let estructura = vista.estructura(ruta);
    r.indice.sumar(ruta, &vista);
    if reglas::ui::es_tsx(ruta) {
        if let Some(hechos) = reglas::ui::indice::extraer(ruta, &vista) {
            r.ui.push(hechos);
        }
    }
    for f in &estructura.funciones {
        if f.lineas < LINEAS_PARA_DUPLICADO || estructura.en_test(f.linea) { continue; }
        let cuerpo = cuerpo_de(&vista, f);
        r.cuerpos.push((ruta.to_owned(), f.linea, cuerpo));
    }
    for regla in reglas::TODAS {
        if regla.aplica(&vista) {
            r.hallazgos.extend(regla.analizar(ruta, &vista));
        }
    }
    r.archivos = 1;
    r
}

/// ¿La cabecera del archivo dice que es generado? Se mira solo lo primero: el aviso va arriba.
pub(crate) fn es_generado(texto: &str) -> bool {
    let cabecera: String = texto.lines().take(5).collect::<Vec<_>>().join("\n").to_ascii_lowercase();
    ["generated by", "do not edit", "@generated", "<auto-generated"]
        .iter().any(|m| cabecera.contains(m))
}

/// Texto del cuerpo de una función, sin comentarios (la vista `codigo` ya los tiene en blanco).
fn cuerpo_de(vista: &Vista, f: &crate::estructura::Funcion) -> String {
    let lineas: Vec<&str> = vista.codigo.split('\n').collect();
    let desde = f.linea.saturating_sub(1);
    let hasta = desde + f.lineas as usize;
    lineas.get(desde..hasta).map_or_else(String::new, |t| t.join("\n"))
}

pub(crate) fn fusionar(mut a: Resultado, b: Resultado) -> Resultado {
    a.generados.extend(b.generados);
    a.hallazgos.extend(b.hallazgos);
    a.cuerpos.extend(b.cuerpos);
    a.indice.absorber(b.indice);
    a.ui.extend(b.ui);
    a.archivos += b.archivos;
    a
}

/// `escaneados: rs=3 ts=10 js=2 css=1 py=4`, sumando por extensión de todo lo analizado.
pub fn formato_escaneados(rutas: &[String]) -> String {
    let mut rs = 0;
    let mut ts = 0;
    let mut js = 0;
    let mut css = 0;
    let mut py = 0;
    for ruta in rutas {
        // La ruta ya es relativa y trae su extensión: no se compone ningún camino.
        match Lenguaje::de(std::path::Path::new(ruta)) {
            Lenguaje::Rust => rs += 1,
            Lenguaje::Ts => ts += 1,
            Lenguaje::Js => js += 1,
            Lenguaje::Css => css += 1,
            Lenguaje::Py => py += 1,
            _ => {}
        }
    }
    format!("escaneados: rs={rs} ts={ts} js={js} css={css} py={py}")
}

/// Punto de entrada de una pasada completa sobre `raiz`.
pub fn analizar_arbol(raiz: &Path) -> Resultado {
    correr(raiz, descubrir::descubrir(raiz), true)
}

/// SG-118: rutas (relativas, con `/`) de módulos que un padre declara con `#[cfg(test)] mod X;`.
/// Solo declaraciones con `;` (fichero aparte); el bloque inline ya lo cubre `rangos_test`.
/// Nombre de un modulo declarado con punto y coma en una linea recortada; None si no lo es.
fn nombre_mod_declarado(linea: &str) -> Option<String> {
    let resto = linea.trim().trim_start_matches("pub ").trim().strip_prefix("mod ")?;
    let nombre: String = resto.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if nombre.is_empty() || !resto.trim_start().ends_with(';') { return None; }
    Some(nombre)
}

/// SG-118: nombres de modulo que un texto declara tras `#[cfg(test)]`, ya como rutas con carpeta.
pub(crate) fn escanea_modulos_test(texto: &str, carpeta: &str, salida: &mut std::collections::HashSet<String>) {
    let lineas: Vec<&str> = texto.lines().collect();
    for (i, l) in lineas.iter().enumerate() {
        if !l.trim().starts_with("#[cfg(test)]") { continue; }
        for sig in lineas.iter().skip(i + 1).take(3) {
            let t = sig.trim();
            if t.is_empty() || t.starts_with("#[") { continue; }
            if let Some(nombre) = nombre_mod_declarado(t) {
                salida.insert(if carpeta.is_empty() { format!("{nombre}.rs") } else { format!("{carpeta}/{nombre}.rs") });
            }
            break;
        }
    }
}

fn modulos_test_declarados(archivos: &[Descubierto]) -> std::collections::HashSet<String> {
    let mut salida = std::collections::HashSet::new();
    for a in archivos {
        if !a.ruta.ends_with(".rs") || a.bytes > TAMANO_MAXIMO { continue; }
        let Ok(texto) = std::fs::read_to_string(&a.absoluta) else { continue };
        let dir = a.ruta.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
        let padre = a.ruta.rsplit('/').next().unwrap_or("");
        let carpeta = if matches!(padre, "mod.rs" | "main.rs" | "lib.rs") { dir.to_owned() } else {
            let stem = padre.trim_end_matches(".rs");
            if dir.is_empty() { stem.to_owned() } else { format!("{dir}/{stem}") }
        };
        escanea_modulos_test(&texto, &carpeta, &mut salida);
    }
    salida
}

#[cfg(test)]
mod pruebas {

    #[test]
    fn sg118_padre_declara_modulo_test() {
        let dir = std::env::temp_dir().join(format!("sentinela-sg118-{}", std::process::id()));
        assert!(std::fs::create_dir_all(dir.join("src/sub")).is_ok());
        let padre = dir.join("src/sub/mod.rs");
        let hijo = dir.join("src/sub/chequeos.rs");
        let bloque = dir.join("src/sub/inline.rs");
        assert!(std::fs::write(&padre, "pub mod normal;\n#[cfg(test)]\nmod chequeos;\n#[cfg(test)]\nmod inline { fn t() {} }\n").is_ok());
        assert!(std::fs::write(&hijo, "fn t() {}\n").is_ok());
        assert!(std::fs::write(&bloque, "fn t() {}\n").is_ok());
        let mk = |ruta: &str, abs: &std::path::Path| Descubierto { ruta: ruta.to_owned(), absoluta: abs.to_path_buf(), bytes: 10 };
        let archivos = vec![mk("src/sub/mod.rs", &padre), mk("src/sub/chequeos.rs", &hijo), mk("src/sub/inline.rs", &bloque)];
        let mods = modulos_test_declarados(&archivos);
        assert!(mods.contains("src/sub/chequeos.rs"), "{mods:?}");
        assert!(!mods.contains("src/sub/inline.rs"), "el bloque inline no es fichero: {mods:?}");
        assert!(!mods.contains("src/sub/normal.rs"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    use super::*;

    /// Un CSS con literal y ningún var() hereda igual los tokens de su base hermana: antes,
    /// sin usos de var(), la base ni se leía y el literal pasaba en silencio (SG-54, Fase 0).
    #[test]
    fn un_literal_sin_var_hereda_los_tokens_de_la_base() {
        let padre = std::env::temp_dir().join(format!("sentinela-motor-proveedor-sin-var-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&padre);
        let base_dir = padre.join("base/interfaz/src");
        let prod = padre.join("p/interfaz/src");
        if std::fs::create_dir_all(&base_dir).is_err() || std::fs::create_dir_all(&prod).is_err() { return; }
        let _ = std::fs::write(base_dir.join("tokens.css"), ":root { --tinta: #000000; }\n");
        let _ = std::fs::write(padre.join("p/interfaz/tsconfig.json"),
            "{ \"include\": [\"../../base/interfaz/src\"] }\n");
        let _ = std::fs::write(prod.join("p.css"), ".mio { color: #111111; }\n");
        let tocados = || descubrir::filtrar_tocados(&padre.join("p"), vec!["interfaz/src/p.css".to_owned()].into_iter());
        let r = correr(&padre.join("p"), tocados(), false);
        assert!(r.hallazgos.iter().any(|h| h.regla == "css-valor-hardcoded"),
            "el literal debe saltar con los tokens de la base: {:?}", r.hallazgos);
        let _ = std::fs::remove_dir_all(&padre);
    }

    /// Los avisos de `sentinela.toml` y los de lectura conviven: antes, la asignación final
    /// borraba los primeros y una excepción rechazada pasaba desapercibida.
    /// Tocar solo `boton.css` no puede inventar una variable indefinida: el token vive en
    /// `tokens.css`, que el cambio no toca. Y sin el token, la regla debe dispararse.
    #[test]
    fn tocar_un_css_resuelve_los_tokens_del_resto_del_arbol() {
        let dir = std::env::temp_dir().join(format!("sentinela-motor-css-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(&dir).is_err() { return; }
        let _ = std::fs::write(dir.join("tokens.css"), ":root { --azul: #0000ff; }
");
        let _ = std::fs::write(dir.join("boton.css"), ".b { color: var(--azul); }
");
        let tocados = || descubrir::filtrar_tocados(&dir, vec!["boton.css".to_owned()].into_iter());
        let r = correr(&dir, tocados(), false);
        assert!(r.hallazgos.iter().all(|h| h.regla != "css-var-indefinida"),
            "falso positivo con el token fuera del alcance: {:?}", r.hallazgos);
        let _ = std::fs::remove_file(dir.join("tokens.css"));
        let r = correr(&dir, tocados(), false);
        assert!(r.hallazgos.iter().any(|h| h.regla == "css-var-indefinida"),
            "sin el token, la variable indefinida debe salir: {:?}", r.hallazgos);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Tocar el CSS no puede inventar una clase huérfana: el `className` vive en un `.tsx` que
    /// el cambio no toca. Sin el consumidor, la regla debe dispararse.
    #[test]
    fn tocar_un_css_resuelve_las_clases_del_resto_del_arbol() {
        let dir = std::env::temp_dir().join(format!("sentinela-motor-clase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(dir.join("src")).is_err() { return; }
        let _ = std::fs::write(dir.join("src/app.tsx"), "export const A = () => <div className=\"boton\" />;\n");
        let _ = std::fs::write(dir.join("src/boton.css"), ".boton { color: #123456; }\n");
        let tocados = || descubrir::filtrar_tocados(&dir, vec!["src/boton.css".to_owned()].into_iter());
        let r = correr(&dir, tocados(), false);
        assert!(r.hallazgos.iter().all(|h| h.regla != "css-clase-huerfana"),
            "falso positivo con el consumidor fuera del alcance: {:?}", r.hallazgos);
        let _ = std::fs::remove_file(dir.join("src/app.tsx"));
        let r = correr(&dir, tocados(), false);
        assert!(r.hallazgos.iter().any(|h| h.regla == "css-clase-huerfana"),
            "sin consumidor, la clase huérfana debe salir: {:?}", r.hallazgos);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un hermano que apunta a la base en su configuración de interfaz es un consumidor de su CSS:
    /// sus usos de clase cuentan. Un hermano que no apunta a la base no tapa ninguna huérfana.
    #[test]
    fn las_clases_de_la_base_las_resuelven_los_hermanos_que_apuntan_a_ella() {
        let padre = std::env::temp_dir().join(format!("sentinela-motor-consumidores-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&padre);
        let base = padre.join("base");
        let consumidor = padre.join("consumidor");
        let ajeno = padre.join("ajeno");
        for dir in [base.join("interfaz/src"), consumidor.join("interfaz/src"), ajeno.join("src")] {
            if std::fs::create_dir_all(&dir).is_err() { return; }
        }
        let _ = std::fs::write(base.join("interfaz/src/estilos.css"),
            ".boton { color: #123456; }\n.sin-uso { color: #654321; }\n");
        // JSONC: con comentarios y coma final, como los `tsconfig.json` reales.
        let _ = std::fs::write(consumidor.join("interfaz/tsconfig.json"),
            "{\n  // heredado de la base\n  \"compilerOptions\": {\n    \"paths\": { \"@base/*\": [\"../../base/interfaz/src/*\"] },\n  },\n}\n");
        let _ = std::fs::write(consumidor.join("interfaz/src/uso.tsx"),
            "export const A = () => <div className=\"boton\" />;\n");
        let _ = std::fs::write(ajeno.join("src/uso.tsx"),
            "export const B = () => <div className=\"boton\" />;\n");
        let huerfanas = |r: &Resultado| -> Vec<String> {
            r.hallazgos.iter().filter(|h| h.regla == "css-clase-huerfana")
                .filter_map(|h| h.mensaje.split('`').nth(1).map(str::to_owned)).collect()
        };
        let r = analizar_arbol(&base);
        assert_eq!(huerfanas(&r), vec!["sin-uso".to_owned()],
            "solo la clase que nadie usa debe salir: {:?}", r.hallazgos);
        let _ = std::fs::remove_file(consumidor.join("interfaz/src/uso.tsx"));
        let r = analizar_arbol(&base);
        assert!(huerfanas(&r).contains(&"boton".to_owned()),
            "sin el consumidor, la clase vuelve a salir: {:?}", huerfanas(&r));
        let _ = std::fs::remove_dir_all(&padre);
    }


    /// Una carpeta con muchos archivos generados no cuenta como módulo sin nombre: esos
    /// archivos se saltan y no son deuda editable.
    #[test]
    fn los_generados_no_abarrotan_su_carpeta() {
        let dir = std::env::temp_dir().join(format!("sentinela-motor-gen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(dir.join("model")).is_err() { return; }
        for i in 0..13 {
            let _ = std::fs::write(
                dir.join(format!("model/a{i}.ts")),
                "/**
 * Generated by orval
 * Do not edit manually.
 */
export type A = string;
",
            );
        }
        let r = analizar_arbol(&dir);
        assert!(r.hallazgos.iter().all(|h| h.regla != "directorio-abarrotado"),
            "generados no deben contar: {:?}", r.hallazgos);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un archivo generado no se analiza: su cabecera lo dice y nadie lo edita a mano.
    #[test]
    fn el_codigo_generado_se_salta() {
        assert!(es_generado("/**\n * Generated by orval 🍺\n * Do not edit manually.\n */\n"));
        assert!(!es_generado("export const a = 1;\n"));
    }

    #[test]
    fn los_avisos_de_excepciones_y_de_lectura_no_se_pisan() {
        let dir = std::env::temp_dir().join(format!("sentinela-motor-avisos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::create_dir_all(&dir).is_err() { return; }
        let _ = std::fs::write(dir.join("a.rs"), "fn a() {}\n");
        // Entrada inválida: sin `regla`, se rechaza con aviso.
        let _ = std::fs::write(dir.join(excepciones::ARCHIVO),
            "[[excepcion]]\nruta = \"a.rs\"\nmotivo = \"motivo suficientemente largo\"\nduenio = \"Wan\"\nhasta = \"2099-01-01\"\n");
        let archivos = vec![
            Descubierto { ruta: "a.rs".into(), absoluta: dir.join("a.rs"), bytes: 9 },
            // El segundo no es UTF-8: la lectura falla y añade su propio aviso.
            Descubierto { ruta: "b.rs".into(), absoluta: dir.join("b.rs"), bytes: 3 },
        ];
        let _ = std::fs::write(dir.join("b.rs"), [0xff, 0xfe, 0xfd]);
        let resultado = correr(&dir, archivos, false);
        assert_eq!(resultado.avisos.len(), 2, "{:?}", resultado.avisos);
        assert!(resultado.avisos.iter().any(|a| a.contains("rechazada")));
        assert!(resultado.avisos.iter().any(|a| a.contains("no se pudo leer")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
