pub async fn uno(State(pool): State<Pool>) -> ApiResult<Json<Cuenta>> {
    let fila = sqlx::query_as("SELECT * FROM cuentas").fetch_one(&pool).await?;
    Ok(Json(fila))
}
