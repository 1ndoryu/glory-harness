pub async fn esperar() {
    std::thread::sleep(std::time::Duration::from_secs(1));
}
async fn tarea(ruta: &Path) {
    let b = std::fs::read(ruta);
    let s = Command::new("ffmpeg").output();
}
