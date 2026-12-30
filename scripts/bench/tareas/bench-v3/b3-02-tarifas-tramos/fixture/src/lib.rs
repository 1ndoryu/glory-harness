pub mod errores;
pub mod modelo;

pub use errores::ErrorTarifa;
pub use modelo::Tramo;

/// Carga tramos desde texto `zona,desde,hasta,precio_centavos`.
/// Contrato completo en docs/contrato.md.
pub fn cargar_tramos(texto: &str) -> Result<Vec<Tramo>, ErrorTarifa> {
    let _ = texto;
    Ok(Vec::new())
}

/// Formatea tramos como texto con cabecera.
/// Contrato completo en docs/contrato.md.
pub fn formatear_tramos(tramos: &[Tramo]) -> String {
    let _ = tramos;
    String::new()
}
