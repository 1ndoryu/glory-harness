pub fn cors(origenes: Vec<String>) -> CorsLayer {
    CorsLayer::new().allow_origin(origenes)
}
