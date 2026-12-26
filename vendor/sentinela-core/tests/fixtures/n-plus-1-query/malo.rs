pub async fn cargar(ids: Vec<i64>) -> u32 {
    let mut total = 0;
    for id in ids {
        total += sqlx::query("SELECT 1").execute(&pool).await.unwrap_or_default().rows_affected() as u32;
    }
    total
}
