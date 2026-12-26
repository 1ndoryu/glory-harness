pub fn abrir(base: &Path, pedida: &str) -> Option<PathBuf> {
    let ruta = base.join(pedida).canonicalize().ok()?;
    ruta.starts_with(base).then_some(ruta)
}
