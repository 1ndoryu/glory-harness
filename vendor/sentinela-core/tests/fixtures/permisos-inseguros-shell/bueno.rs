pub fn abrir(p: &Path) {
    let _ = std::fs::set_permissions(p, Permissions::from_mode(0o755));
}
