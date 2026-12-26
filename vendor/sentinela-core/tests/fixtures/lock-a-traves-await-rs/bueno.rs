pub async fn tocar(estado: Arc<Mutex<u32>>) {
    let valor = { *estado.lock().unwrap() };
    consulta().await;
    println!("{valor}");
}
