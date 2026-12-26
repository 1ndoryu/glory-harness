pub async fn contar(con: &rusqlite::Connection) -> usize {
    con.query_row("SELECT count(*) FROM filas", [], |r| r.get(0)).unwrap_or(0)
}
