pub fn limpiar(nombre: &str) {
    Command::new("rm").arg("-rf").arg(nombre);
}
