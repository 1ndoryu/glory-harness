/*! Motor léxico y reglas de `sentinela`.

Una regla = un archivo en `reglas/` (< 150 líneas) con su carpeta de fixtures. El motor recorre el
repo respetando `.gitignore`, pre-procesa cada archivo una sola vez y corre las reglas en
paralelo.

[por que el motor no toca el taller] `sentinela-core` es puro: recibe una raíz y devuelve
hallazgos. Así se prueba entero en el taller con fixtures, sin red ni base de datos. */

pub mod descubrir;
pub mod excepciones;
pub mod estructura;
pub mod guardia;
pub mod hallazgo;
pub mod lenguaje;
pub mod memoria;
pub mod motor;
pub mod regla;
pub mod reglas;
pub mod sarif;
pub mod vista;

pub use guardia::{evaluar_comando_portatil, evaluar_comando_portatil_con, evaluar_tokens_portatil, BloqueoPortatil, PoliticaGuardia, ReglaComando};
pub use memoria::{analizar_archivos_en_memoria, formatear_para_agente};
pub use reglas::{snippets, sugerencias};
