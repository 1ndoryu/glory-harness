/*! Tabla central de reglas.

Cada regla vive en su propio archivo `<regla>.rs`, por debajo de 150 líneas, con una carpeta
`tests/fixtures/<regla>/{positivo,negativo}` en la raíz del repo. Aquí solo se registran.

[por que una tabla estática] Añadir una regla es un archivo y una línea; el compilador avisa si se
olvida cualquiera de las dos y el orden de la tabla es el de la salida, así que dos pasadas
coinciden. */

pub mod apoyo;
pub mod css;
pub mod rust;
pub mod seguridad;
pub mod snippets;
pub mod sugerencias;
pub mod ts;
pub mod ui;
pub mod universal;

use crate::regla::Regla;

pub const TODAS: &[&dyn Regla] = &[
    // Universal
    &universal::archivo_enorme::ArchivoEnorme,
    &universal::funcion_larga::FuncionLarga,
    &universal::anidacion_excesiva::AnidacionExcesiva,
    &universal::parametros_excesivos::ParametrosExcesivos,
    &universal::directorio_abarrotado::DirectorioAbarrotado,
    &universal::errores::error_silenciado::ErrorSilenciado,
    &universal::errores::error_enmascarado::ErrorEnmascarado,
    &universal::errores::except_desnudo::ExceptDesnudo,
    &universal::python::subprocess_shell::SubprocessShell,
    &universal::python::comparacion_none::ComparacionNone,
    &universal::codigo_incompleto::CodigoIncompleto,
    &universal::emoji_en_codigo::EmojiEnCodigo,
    &universal::git_add_all::GitAddAll,
    &universal::higiene::supresion_sin_justificacion::SupresionSinJustificacion,
    &universal::higiene::supresion_sin_uso::SupresionSinUso,
    &universal::higiene::test_desactivado_o_vacio::TestDesactivadoOVacio,
    &universal::estructura::fan_out_excesivo::FanOutExcesivo,
    &universal::estructura::cast_doble_inseguro::CastDobleInseguro,
    // Seguridad
    &seguridad::secreto::secreto_hardcodeado::SecretoHardcodeado,
    &seguridad::secreto::secreto_en_log::SecretoEnLog,
    &seguridad::sql_interpolado::SqlInterpolado,
    &seguridad::eval_en_codigo::EvalEnCodigo,
    &seguridad::n_plus_1::NPlus1Query,
    &seguridad::toctou_select_insert::ToctouSelectInsert,
    &seguridad::shell_interpolado::ShellInterpolado,
    &seguridad::shell_remoto_interpolado::ShellRemotoInterpolado,
    &seguridad::html_sin_sanitizar::HtmlSinSanitizar,
    &seguridad::mime_type_cliente::MimeTypeCliente,
    &seguridad::cors_abierto::CorsAbierto,
    &seguridad::permisos_inseguros_shell::PermisosInsegurosShell,
    // Rust
    &rust::lock_a_traves_de_await::LockATravesDeAwait,
    &rust::block_en_async::BlockEnAsync,
    &rust::rusqlite_en_async::RusqliteEnAsync,
    &rust::clone_bajo_lock::CloneBajoLock,
    &rust::seguridad::path_join_sin_canonicalize::PathJoinSinCanonicalize,
    &rust::handler_accede_bd::HandlerAccedeBd,
    &rust::ruta_post_sin_rate_limit::RutaPostSinRateLimit,
    &rust::sqlx_sin_macro::SqlxSinMacro,
    &rust::seguridad::unsafe_sin_justificacion::UnsafeSinJustificacion,
    &rust::seguridad::panico_en_produccion::PanicoEnProduccion,
    &rust::seguridad::resultado_ignorado::ResultadoIgnorado,
    &rust::cliente_http_por_llamada::ClienteHttpPorLlamada,
    // TypeScript / React
    &ts::estilo::any_explicito::AnyExplicito,
    &ts::estilo::non_null_assertion::NonNullAssertion,
    &ts::estilo::console_en_produccion::ConsoleEnProduccion,
    &ts::red::promise_sin_catch::PromiseSinCatch,
    &ts::red::handler_sin_trycatch::HandlerSinTrycatch,
    &ts::red::fetch_sin_timeout::FetchSinTimeout,
    &ts::estilo::cola_sin_limite::ColaSinLimite,
    &ts::react::usestate_excesivo::UseStateExcesivo,
    &ts::react::useeffect_sin_cleanup::UseEffectSinCleanup,
    &ts::red::listen_sin_cleanup::ListenSinCleanup,
    &ts::react::mutacion_directa_estado::MutacionDirectaEstado,
    &ts::react::update_optimista_sin_rollback::UpdateOptimistaSinRollback,
    &ts::react::zustand_sin_selector::ZustandSinSelector,
    &ts::react::zustand_sin_selector::ZustandObjetoSelector,
    &ts::estilo::mixed_barrel_logic::MixedBarrelLogic,
    &ts::red::api_obsoleta::ApiObsoleta,
    &ts::red::promesa_flotante::PromesaFlotante,
    // UI
    &ui::input_numerico_crudo::InputNumericoCrudo,
];

/// Las que necesitan el árbol entero; el motor las llama una vez con la raíz y las rutas.
///
/// `completa`: la pasada es sobre todo el árbol (`--all`, `check --todos`, `analizar_arbol`). En
/// parcial las reglas que recorren el árbol por su cuenta (`higiene-cargo`) se limitan a lo tocado.
pub fn agregadas(raiz: &std::path::Path, rutas: &[String], completa: bool) -> Vec<crate::hallazgo::Hallazgo> {
    let mut salida = universal::directorio_abarrotado::hallazgos(rutas);
    salida.extend(rust::higiene_cargo::hallazgos(raiz, if completa { None } else { Some(rutas) }));
    salida.extend(ts::red::api_endpoint_faltante::hallazgos(raiz, rutas));
    salida.extend(universal::estructura::import_circular::ImportCircular::hallazgos(raiz, rutas));
    // Lee el `Cargo.toml` para saber qué sintaxis entiende el `axum` del proyecto.
    salida.extend(rust::axum_ruta_sintaxis::hallazgos(raiz, rutas));
    salida.extend(seguridad::tauri_seguridad::hallazgos(raiz, rutas, completa));
    salida.extend(ui::input_numerico_crudo::hallazgos_html(raiz, rutas, completa));
    salida.extend(ui::primitiva_nativa::hallazgos(raiz, rutas, completa));
    salida.extend(universal::integridad::archivo_truncado::hallazgos(raiz, rutas, completa));
    salida
}

/// Reglas que deciden por árbol y no están en `TODAS` (no reciben `(ruta, vista)`).
///
/// [por que una lista] El arnés de testigos recorre `TODAS`; sin esta lista, una regla de árbol
/// nueva pasaría la prueba sin que nadie comprobara sus testigos. La lista es la fuente y el
/// arnés la lee, así que una regla que falte se ve como testigo huérfano.
pub const DE_ARBOL: &[&str] = &[
    "directorio-abarrotado",
    "higiene-cargo",
    "api-endpoint-faltante",
    "import-circular",
    "axum-ruta-sintaxis-rs",
    "tauri-seguridad",
    "css-var-indefinida",
    "css-inline-prohibido",
    "css-valor-hardcoded",
    "css-clase-huerfana",
    "css-token-duplicado",
    "css-especificacion-diseno-local",
    "ui-primitiva-cruda",
    "ui-primitiva-duplicada",
    "archivo-truncado",
];

/// Descripción de cada regla de árbol, para `sentinela reglas` y `sentinela explicar`.
///
/// [por que aquí] El catálogo impreso omitía `DE_ARBOL` entera y ocultaba reglas bloqueantes
/// (SG-54, Fase 0): la descripción vive junto a la lista para que una regla nueva no pueda
/// existir sin aparecer.
pub fn descripcion_de_arbol(nombre: &str) -> &'static str {
    match nombre {
        "directorio-abarrotado" => "Carpetas con más de 12 archivos fuente",
        "higiene-cargo" => "Dependencias y rutas absolutas en Cargo.toml",
        "api-endpoint-faltante" => "Endpoints consumidos sin declarar en openapi.json",
        "import-circular" => "Ciclos de importación entre módulos",
        "axum-ruta-sintaxis-rs" => "Sintaxis de rutas ajena a la versión de axum del proyecto",
        "tauri-seguridad" => "CSP nula/ausente, withGlobalTauri, IPC remoto y capabilities peligrosas en Tauri",
        "css-var-indefinida" => "var(--x) sin token declarado en el árbol ni en su base",
        "css-inline-prohibido" => "Estilos en línea desde TS/JS fuera de setProperty de tokens",
        "css-valor-hardcoded" => "Color o tamaño literal donde el proyecto ya tiene tokens",
        "css-clase-huerfana" => "Clase definida en CSS que ningún archivo usa",
        "css-token-duplicado" => "Dos tokens con el mismo valor en el mismo ámbito",
        "css-especificacion-diseno-local" => "Receta visual local en una clase interactiva que duplica el sistema de diseño",
        "ui-primitiva-cruda" => "Control HTML nativo fuera del componente que lo centraliza",
        "ui-primitiva-duplicada" => "Dos archivos envolviendo la misma primitiva UI",
        "archivo-truncado" => "Archivo cortado a mitad de escritura (JSON inválido, llaves/cadenas/comentarios abiertos)",
        _ => "Regla de árbol",
    }
}

/// Las reglas CSS, resueltas por el motor sobre el índice que ya fundió todos los archivos.
///
/// [por que no están en `agregadas`] `agregadas` relee del disco lo que necesita; el índice CSS
/// sale de la misma lectura paralela que la pasada normal, así que el motor lo pasa ya hecho.
pub fn css(indice: &css::indice::Indice) -> Vec<crate::hallazgo::Hallazgo> {
    let mut salida = css::var_indefinida::hallazgos(indice);
    salida.extend(css::inline_prohibido::hallazgos(indice));
    salida.extend(css::valor_hardcoded::hallazgos(indice));
    salida.extend(css::clase_huerfana::hallazgos(indice));
    salida.extend(css::token_duplicado::hallazgos(indice));
    salida.extend(css::especificacion_diseno_local::hallazgos(indice));
    salida
}
