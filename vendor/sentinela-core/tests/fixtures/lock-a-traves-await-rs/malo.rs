pub async fn tocar(estado: Arc<Mutex<u32>>) {
    let guard = estado.lock().unwrap();
    consulta().await;
    println!("{}", *guard);
}
