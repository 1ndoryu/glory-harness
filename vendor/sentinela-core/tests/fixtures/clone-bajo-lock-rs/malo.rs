pub fn leer(estado: &Mutex<Vec<u8>>) -> Vec<u8> {
    let guard = estado.lock().unwrap();
    let copia = guard.clone();
    copia
}
