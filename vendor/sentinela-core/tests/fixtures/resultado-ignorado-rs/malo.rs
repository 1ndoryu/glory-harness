pub fn limpiar(ruta: &Path) {
    let _ = std::fs::remove_file(ruta);
}
pub fn lanzar() {
    let _ = Command::new("git").status();
}
