pub async fn borrar(pool: &Pool, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query("DELETE FROM filas WHERE id = $1").bind(id).execute(pool).await?;
    Ok(())
}
