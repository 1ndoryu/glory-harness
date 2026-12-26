static CLIENTE: OnceLock<reqwest::Client> = OnceLock::new();
pub fn cliente() -> reqwest::Client {
    CLIENTE.get_or_init(|| reqwest::Client::builder().timeout(Duration::from_secs(5)).build().unwrap()).clone()
}
