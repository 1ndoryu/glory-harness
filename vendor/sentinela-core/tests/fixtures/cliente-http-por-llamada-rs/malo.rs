pub fn llamar(url: &str) {
    let c = reqwest::Client::new();
    let r = reqwest::get(url);
}
