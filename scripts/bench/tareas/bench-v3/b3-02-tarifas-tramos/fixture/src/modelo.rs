#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tramo {
    pub zona: String,
    pub zona_original: String,
    pub desde: u32,
    pub hasta: u32,
    pub precio_centavos: u32,
}
