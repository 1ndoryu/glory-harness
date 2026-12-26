/*! Reglas de seguridad y de datos: lo que no puede llegar a producción. */

pub mod cors_abierto;
pub mod eval_en_codigo;
pub mod html_sin_sanitizar;
pub mod mime_type_cliente;
pub mod n_plus_1;
pub mod permisos_inseguros_shell;
pub mod secreto_en_log;
pub mod secreto_hardcodeado;
pub mod shell_interpolado;
pub mod shell_remoto_interpolado;
pub mod sql_interpolado;
pub mod tauri_seguridad;
pub mod toctou_select_insert;
