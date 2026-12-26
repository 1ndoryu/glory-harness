pub fn carga(ruta: &str) -> std::io::Result<Vec<u8>> {
    std::fs::read(ruta)
}
pub fn externa() -> Result<(), Error> {
    Ok(())
}
