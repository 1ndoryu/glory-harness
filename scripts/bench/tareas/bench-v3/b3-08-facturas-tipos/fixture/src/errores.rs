#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorFactura {
    Campos { linea: usize },
    Numero { linea: usize },
    Fecha { linea: usize },
    Estado { linea: usize },
    Importe { linea: usize },
    Cliente { linea: usize },
}
