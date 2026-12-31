#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Emitida,
    Pagada,
    Anulada,
}

impl Estado {
    pub fn como_texto(&self) -> &'static str {
        match self {
            Estado::Emitida => "emitida",
            Estado::Pagada => "pagada",
            Estado::Anulada => "anulada",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Factura {
    pub numero: String,
    pub fecha: String,
    pub estado: Estado,
    pub importe_centavos: u32,
    pub cliente: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumen {
    pub total_centavos: u32,
    pub por_cliente: Vec<(String, u32)>,
}
