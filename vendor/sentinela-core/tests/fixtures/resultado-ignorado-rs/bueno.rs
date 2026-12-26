pub fn limpiar(ruta: &Path) {
    // limpieza best-effort: si el archivo ya no existe no importa nada
    let _ = std::fs::remove_file(ruta);
}
