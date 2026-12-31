#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Existencia {
    pub codigo: String,
    pub codigo_original: String,
    pub pasillo: String,
    pub cantidad: u32,
    pub minimo: u32,
}
