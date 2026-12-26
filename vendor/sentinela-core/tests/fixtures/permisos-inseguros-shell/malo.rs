pub fn abrir(p: &Path) {
    let _ = std::fs::set_permissions(p, Permissions::from_mode(0o777));
}
pub fn shell(dir: &str) {
    Command::new("chmod").args(["-R", "777", dir]);
}
