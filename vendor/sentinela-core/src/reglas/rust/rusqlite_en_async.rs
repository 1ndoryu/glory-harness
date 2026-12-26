/*! `rusqlite-bloqueante-en-async`: `rusqlite` síncrono dentro de una función async.

[por que] `rusqlite` bloquea el hilo mientras corre la consulta; bajo `tokio` es el mismo bloqueo
que `block_on`. Lo correcto es `spawn_blocking` o `tokio-rusqlite`. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Lo que ejecuta contra SQLite. La forma habitual es un método sobre la conexión
/// (`con.query_row(...)`), no la ruta completa del crate: sin `.query/.execute/.prepare` la regla
/// no vería el caso real.
static EJECUTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(
        r"\brusqlite::(Connection|Transaction|params!|query|execute)|\.(query_row|query_map|query|execute|execute_batch|prepare|prepare_cached)\s*\(",
    )
});
/// Que el archivo importe `rusqlite`: sin esto, cualquier `.query(` de otro crate dispararía.
static USA_RUSQLITE: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\brusqlite\b"));
static HAY_ASYNC: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\basync\s+(fn|move|block)\b")
});

pub struct RusqliteEnAsync;

/// ¿La mención de `rusqlite` es solo un tipo en una firma, no una llamada que bloquee?
///
/// [por que por posición] `fn contar(con: &rusqlite::Connection)` no ejecuta nada; lo que bloquea
/// es `rusqlite::Connection::open`, una `query`, un `execute`. Se exige que la línea ejecute: un
/// paréntesis de llamada o un método sobre la conexión.
fn es_solo_tipo(linea: &str) -> bool {
    let t = linea.trim_start();
    if ["fn ", "pub fn ", "pub async fn ", "async fn ", "struct ", "enum ", "impl ", "use ", "type "]
        .iter()
        .any(|p| t.starts_with(p))
    {
        return true;
    }
    // Un parámetro (`con: &rusqlite::Connection,`) o un campo de estructura: no hay llamada.
    // Una línea que ejecuta (`con.query_row(...)`, `Connection::open(...)`) sí cuenta.
    let construye = t.contains("Connection::open") || t.contains("Connection::open_in_memory");
    !construye && !t.contains(".query") && !t.contains(".execute") && !t.contains(".prepare")
}

/// ¿La línea `i` está dentro de un `spawn_blocking(...)` todavía abierto?
///
/// [por que no basta la misma línea] El caso correcto casi siempre abre el cierre en una línea y
/// consulta en la siguiente. Se cuenta la profundidad de llaves desde la apertura; con
/// `spawn_blocking(move || {` esa misma línea deja el nivel en 1.
fn en_spawn_blocking(lineas: &[&str], i: usize) -> bool {
    let mut nivel = 0i32;
    let mut dentro = false;
    for (n, linea) in lineas.iter().enumerate() {
        if n == i {
            return dentro || linea.contains("spawn_blocking");
        }
        // [por que `||`] La clausura abre con `|| {`; sin contar la doble barra como apertura la
        // línea del `spawn_blocking` cerraría con nivel 0 y el bloque no quedaría abierto.
        if let Some(p) = linea.find("spawn_blocking") {
            dentro = true;
            nivel = linea.get(p..).map_or(0, |resto| resto.matches("||").count()) as i32;
        }
        if dentro {
            nivel += linea.matches('{').count() as i32 - linea.matches('}').count() as i32;
            if nivel <= 0 { dentro = false; }
        }
    }
    false
}

impl Regla for RusqliteEnAsync {
    fn nombre(&self) -> &'static str { "rusqlite-bloqueante-en-async" }
    fn familia(&self) -> Familia { Familia::Rust }
    fn descripcion(&self) -> &'static str { "`rusqlite` bloqueante dentro de una función async" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(conexion), Some(usa), Some(es_async)) =
            (EJECUTA.as_ref(), USA_RUSQLITE.as_ref(), HAY_ASYNC.as_ref())
        else {
            return Vec::new();
        };
        if !es_async.is_match(&vista.codigo) || !usa.is_match(&vista.codigo) { return Vec::new(); }
        let e = vista.estructura(ruta);
        let lineas: Vec<&str> = vista.codigo.split('\n').collect();
        lineas.iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if apoyo::es_definicion_de_patron(l) { return false; }
                !e.en_test(ln)
                    && conexion.is_match(l)
                    // La firma no bloquea nada: `con: &rusqlite::Connection` es solo un tipo. Lo
                    // que bloquea es abrir o ejecutar; eso se mira debajo.
                    && !es_solo_tipo(l)
                    && !en_spawn_blocking(&lineas, *i)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "`rusqlite` bloquea el hilo async; envuélvelo en `spawn_blocking`"))
            .collect()
    }
}
