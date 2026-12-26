pub async fn contar(con: Arc<Mutex<rusqlite::Connection>>) -> usize {
    tokio::task::spawn_blocking(move || {
        let con = con.lock().unwrap();
        con.query_row("SELECT count(*) FROM filas", [], |r| r.get(0)).unwrap_or(0)
    }).await.unwrap_or(0)
}
