pub fn cors() -> CorsLayer {
    CorsLayer::permissive()
}
pub fn cors2() -> CorsLayer {
    CorsLayer::new().allow_origin(Any)
}
