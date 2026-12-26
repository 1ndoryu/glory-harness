pub async fn cargar(ids: Vec<i64>) -> u32 {
    sqlx::query("SELECT count(*) FROM filas WHERE id = ANY($1)").execute(&pool).await.unwrap_or_default().rows_affected() as u32
}
