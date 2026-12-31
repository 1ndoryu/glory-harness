pub mod errores;
pub mod legado;
pub mod modelo;

pub use errores::ErrorFactura;
pub use modelo::{Estado, Factura, Resumen};

/// Carga facturas desde texto `numero|fecha|estado|importe|cliente`.
/// Contrato completo en docs/contrato.md.
pub fn cargar_facturas(texto: &str) -> Result<Vec<Factura>, ErrorFactura> {
    let _ = texto;
    Ok(Vec::new())
}

/// Resume total y por cliente de las facturas no anuladas.
/// Contrato completo en docs/contrato.md.
pub fn resumir_facturas(facturas: &[Factura]) -> Resumen {
    let _ = facturas;
    Resumen {
        total_centavos: 0,
        por_cliente: Vec::new(),
    }
}

/// Formatea el resumen como texto `TOTAL|...`.
/// Contrato completo en docs/contrato.md.
pub fn formatear_resumen(resumen: &Resumen) -> String {
    let _ = resumen;
    String::new()
}
