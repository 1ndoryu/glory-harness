pub fn leer(estado: &Arc<Mutex<Vec<u8>>>) -> Arc<Mutex<Vec<u8>>> {
    let guard = estado.lock().unwrap();
    let copia = Arc::clone(estado);
    copia
}
