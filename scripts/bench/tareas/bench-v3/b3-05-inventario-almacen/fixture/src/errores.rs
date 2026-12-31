#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorAlmacen {
    Campos { linea: usize },
    Codigo { linea: usize },
    Pasillo { linea: usize },
    Cantidad { linea: usize },
    Minimo { linea: usize },
    Duplicado { linea: usize },
}
