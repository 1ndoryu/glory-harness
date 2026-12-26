pub async fn uno(State(repo): State<Repo>) -> ApiResult<Json<Cuenta>> {
    Ok(Json(repo.cuenta().await?))
}
