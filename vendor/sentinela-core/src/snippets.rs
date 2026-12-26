/*! SG-128: snippets `malo`/`bueno` minimos por regla, para `sentinela explicar`.

La tabla la genera `build.rs` desde `tests/fixtures/<regla>` (primera linea no vacia de
cada testigo): cero deriva con los testigos que el arnes de fixtures ya vigila. */

include!(concat!(env!("OUT_DIR"), "/arr_snippets.rs"));

/// Snippet (malo, bueno) de una regla, o None si no tiene carpeta de fixtures.
pub fn de(regla: &str) -> Option<(&'static str, &'static str)> {
    SNIPPETS.iter().find(|(n, _, _)| *n == regla).map(|(_, malo, bueno)| (*malo, *bueno))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// SG-128: toda carpeta de fixtures tiene su snippet malo y bueno no vacios.
    #[test]
    fn sg128_todo_testigo_tiene_snippet() {
        for (nombre, malo, bueno) in SNIPPETS {
            assert!(!malo.is_empty(), "{nombre} sin snippet malo");
            assert!(!bueno.is_empty(), "{nombre} sin snippet bueno");
        }
        assert!(de("sql-interpolado").is_some());
    }
}
