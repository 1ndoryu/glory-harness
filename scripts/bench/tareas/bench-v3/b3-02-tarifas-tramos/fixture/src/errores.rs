#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorTarifa {
    LineaInvalida { numero: usize },
    RangoInvalido { numero: usize },
}
