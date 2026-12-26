/*! `block-en-async-rs`: bloqueo del hilo del ejecutor dentro de una función async.

[por que] `block_on`, `thread::sleep`, la E/S sincrona de `std::fs`, esperar un
proceso con `Command` o un cliente `reqwest::blocking` detienen todas las tareas de
ese hilo, no solo la que espera. Si de verdad hace falta, `spawn_blocking` lo declara
y esta regla lo respeta (SG-126: cuerpo multilinea exento entero desde SG-123). */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static BLOQUEO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    // SG-126: std::fs sincrono (llamadas), reqwest::blocking y Command::output/status directos.
    apoyo::compilar(r"(\bblock_on\s*\(|std::thread::sleep\s*\(|\bthread::sleep\s*\(|\bstd::fs::(read|write|read_to_string|read_to_end|remove_file|remove_dir|remove_dir_all|create_dir|create_dir_all|rename|copy|metadata|canonicalize|hard_link|symlink_metadata)\s*\(|reqwest::blocking::|\bCommand::(output|status)\s*\()")
});
/// SG-126: `.output()`/`.status()` de un `Command` se reconocen por la ventana previa.
static SALIDA_DE_PROCESO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(output|status)\s*\(\s*\)")
});
static HAY_ASYNC: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\basync\s+(fn|move|block)\b")
});

/// Marca cada línea que está dentro de una función o bloque `async` (por llaves de `codigo`).
///
/// [por que por tramo] Antes bastaba con que el archivo tuviera un `async` en cualquier parte:
/// un `std::thread::sleep` en un hilo propio del mismo archivo se marcaba aunque no tocara el
/// ejecutor. Las llaves se cuentan sobre `codigo`, donde las cadenas ya están en blanco.
fn lineas_en_async(codigo: &str, es_async: &Regex) -> Vec<bool> {
    let mut res = Vec::new();
    let mut pila: Vec<bool> = Vec::new();
    let mut pendiente = false;
    let mut profundidad = 0usize;
    for linea in codigo.split('\n') {
        if es_async.is_match(linea) { pendiente = true; }
        let marca = profundidad > 0 || pendiente;
        for ch in linea.chars() {
            match ch {
                '{' => abrir_llave(&mut pila, &mut pendiente, &mut profundidad),
                '}' => cerrar_llave(&mut pila, &mut profundidad),
                _ => {}
            }
        }
        res.push(marca);
    }
    res
}

fn abrir_llave(pila: &mut Vec<bool>, pendiente: &mut bool, profundidad: &mut usize) {
    pila.push(*pendiente);
    if *pendiente {
        *profundidad += 1;
        *pendiente = false;
    }
}

fn cerrar_llave(pila: &mut Vec<bool>, profundidad: &mut usize) {
    if let Some(async_block) = pila.pop() {
        if async_block { *profundidad = profundidad.saturating_sub(1); }
    }
}


/// SG-123: lineas dentro de un bloque `spawn_blocking(...)` (por llaves, como el async).
/// Antes solo se eximia la linea que llevaba el nombre y el cuerpo multilinea disparaba.
fn lineas_en_spawn_blocking(codigo: &str) -> Vec<bool> {
    let mut res = Vec::new();
    let mut pila: Vec<bool> = Vec::new();
    let mut pendiente = false;
    let mut dentro = 0usize;
    for linea in codigo.split('\n') {
        if linea.contains("spawn_blocking") { pendiente = true; }
        let marca = dentro > 0 || pendiente;
        for ch in linea.chars() {
            match ch {
                '{' => { pila.push(pendiente); if pendiente { dentro += 1; pendiente = false; } }
                '}' => if let Some(abierto) = pila.pop() { if abierto { dentro = dentro.saturating_sub(1); } },
                _ => {}
            }
        }
        res.push(marca);
    }
    res
}

pub struct BlockEnAsync;

impl Regla for BlockEnAsync {
    fn nombre(&self) -> &'static str { "block-en-async-rs" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "Bloqueo del ejecutor dentro de una función async" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(bloqueo), Some(es_async), Some(salida)) = (BLOQUEO.as_ref(), HAY_ASYNC.as_ref(), SALIDA_DE_PROCESO.as_ref()) else { return Vec::new() };
        if !es_async.is_match(&vista.codigo) { return Vec::new() };
        let e = vista.estructura(ruta);
        let dentro_async = lineas_en_async(&vista.codigo, es_async);
        let en_spawn = lineas_en_spawn_blocking(&vista.codigo);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        let mut salida_h = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let ln = i + 1;
            if apoyo::es_definicion_de_patron(l) || e.en_test(ln) { continue; }
            if !dentro_async.get(i).copied().unwrap_or(false) { continue; }
            if en_spawn.get(i).copied().unwrap_or(false) { continue; }
            // SG-126: `.output()`/`.status()` a secas solo cuentan si salen de un Command cercano.
            let es_salida = salida.is_match(l) && !l.contains("tokio::process")
                && (0..=3).any(|k| i >= k && lineas[i - k].contains("Command::new"));
            if !bloqueo.is_match(l) && !es_salida { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            salida_h.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "bloquea el hilo del ejecutor; usa `.await` (tokio::fs/process) o `spawn_blocking`"));
        }
        salida_h
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    #[test]
    fn el_hilo_propio_no_se_confunde_con_el_ejecutor() {
        let fuente = "fn hilo() {\n    std::thread::sleep(d);\n}\n\npub fn lanzar() {\n    tokio::spawn(async move {\n        let _ = 1;\n    });\n}\n";
        let vista = Vista::nueva(Lenguaje::Rust, fuente.to_owned());
        assert!(BlockEnAsync.analizar("a.rs", &vista).is_empty());
    }

    /// SG-123: el cuerpo multilinea de un spawn_blocking queda exento entero, no solo su primera linea.
    #[test]
    fn sg123_spawn_blocking_multilinea_queda_exento() {
        let fuente = "async fn tarea() {\n    tokio::task::spawn_blocking(|| {\n        std::thread::sleep(d);\n    }).await;\n}\n";
        let vista = Vista::nueva(Lenguaje::Rust, fuente.to_owned());
        assert!(BlockEnAsync.analizar("a.rs", &vista).is_empty(), "el sleep va en un hilo declarado");
    }

    /// SG-126: std::fs, Command::output en cadena y reqwest::blocking disparan en async;
    /// tokio::fs, tokio::process y spawn_blocking multilinea no.
    #[test]
    fn sg126_bloqueo_ampliado_en_async_dispara() {
        let fs = "async fn t() {\n    let b = std::fs::read(ruta);\n}\n";
        assert_eq!(BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, fs.to_owned())).len(), 1);
        let cmd = "async fn t() {\n    let s = Command::new(\"ffmpeg\")\n        .args([\"-i\", x])\n        .output();\n}\n";
        let h = BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, cmd.to_owned()));
        assert_eq!(h.len(), 1, "{h:?}");
        assert_eq!(h[0].linea, 4);
        let blocking = "async fn t() {\n    let c = reqwest::blocking::Client::new();\n}\n";
        assert_eq!(BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, blocking.to_owned())).len(), 1);
        let tokio_fs = "async fn t() {\n    let b = tokio::fs::read(ruta).await;\n}\n";
        assert!(BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, tokio_fs.to_owned())).is_empty());
        let en_spawn = "async fn t() {\n    tokio::task::spawn_blocking(|| {\n        let b = std::fs::read(ruta);\n    }).await;\n}\n";
        assert!(BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, en_spawn.to_owned())).is_empty());
        let fuera = "fn t() {\n    let b = std::fs::read(ruta);\n}\nasync fn u() {}\n";
        assert!(BlockEnAsync.analizar("a.rs", &Vista::nueva(Lenguaje::Rust, fuera.to_owned())).is_empty());
    }

    #[test]
    fn el_sleep_en_async_si_se_marca() {
        let fuente = "async fn tarea() {\n    std::thread::sleep(d);\n}\n";
        let vista = Vista::nueva(Lenguaje::Rust, fuente.to_owned());
        let hallazgos = BlockEnAsync.analizar("a.rs", &vista);
        assert_eq!(hallazgos.len(), 1, "{hallazgos:?}");
        assert_eq!(hallazgos[0].linea, 2);
    }
}
