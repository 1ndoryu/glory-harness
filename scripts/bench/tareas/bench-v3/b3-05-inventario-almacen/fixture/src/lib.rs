pub mod errores;
pub mod modelo;

pub use errores::ErrorAlmacen;
pub use modelo::Existencia;

/// Carga existencias desde texto `codigo;pasillo;cantidad;minimo`.
/// Contrato completo en docs/contrato.md.
pub fn cargar_existencias(texto: &str) -> Result<Vec<Existencia>, ErrorAlmacen> {
    let _ = texto;
    Ok(Vec::new())
}

/// Lista códigos que necesitan reposición, ordenados por faltante.
/// Contrato completo en docs/contrato.md.
pub fn listar_reposicion(existencias: &[Existencia]) -> Vec<String> {
    let _ = existencias;
    Vec::new()
}

/// Formatea existencias como texto con cabecera.
/// Contrato completo en docs/contrato.md.
pub fn formatear_existencias(existencias: &[Existencia]) -> String {
    let _ = existencias;
    String::new()
}
