pub fn carga(ruta: &str) -> Vec<u8> {
    std::fs::read(ruta).unwrap()
}
pub fn externa() {
    panic!("sin red");
}
