/*! Reglas de Rust de riesgo: pánico en producción, `unsafe`, rutas y resultados ignorados.

[por que esta subcarpeta] `directorio-abarrotado` marca más de 12 archivos fuente en un
directorio, y una regla no debe eximir a la carpeta de la que ella misma vive. */

pub mod panico_en_produccion;
pub mod path_join_sin_canonicalize;
pub mod resultado_ignorado;
pub mod unsafe_sin_justificacion;
