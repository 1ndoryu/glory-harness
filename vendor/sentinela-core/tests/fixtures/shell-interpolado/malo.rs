pub fn limpiar(nombre: &str) {
    Command::new("sh").arg("-c").arg(format!("rm -rf {nombre}"));
}
