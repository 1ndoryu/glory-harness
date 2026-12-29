/*! Reglas de Rust que `clippy` no cubre o no puede ver entre líneas. */

pub mod axum_ruta_sintaxis;
pub mod block_en_async;
pub mod cliente_http_por_llamada;
pub mod clone_bajo_lock;
pub mod handler_accede_bd;
pub mod higiene_cargo;
pub mod lock_a_traves_de_await;
pub mod rusqlite_en_async;
pub mod ruta_post_sin_rate_limit;
pub mod seguridad;
pub mod sqlx_sin_macro;
