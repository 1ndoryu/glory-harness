# Origen de `sentinela-core` vendorizado

Copia vendorizada de `sentinela/crates/sentinela-core` (MIT OR Apache-2.0) para que `glory-harness` compile sin depender de un checkout hermano (Colab, CI y clones independientes). El `Cargo.toml` se adaptó a paquete autónomo (sin `workspace = true`); el código fuente no se modifica.

Sincronizaciones:

- V57: `sentinela` `894db34`.
- V64: base `eabcfa1` + rama `gh/py-core` (`1d3dc15`, SG-213 F1-F2: análisis de Python). Se copiaron `src/`, `build.rs` y `tests/fixtures/` (normalizados a LF); `Cargo.toml` conserva la adaptación autónoma y la versión quedó alineada en `1.0.0`.
- V69: `gh/py-core` `9e9ccbd` (falso positivo de `error-silenciado` en el `except: pass` de una aserción con `else: raise`). Solo cambia `src/reglas/universal/error_silenciado.rs`.
- V82: `main` `5b983db` (incluye `gh/py-core` `9e9ccbd` ya fusionado). Se copiaron `src/`, `build.rs` y `tests/` completos (normalizados a LF): reglas `except-desnudo` y UI para `.ts`/fábricas DOM (`fabricas.rs`, `primitiva_nativa.rs`), ajustes en `archivo-truncado`, `error-silenciado`/`error-enmascarado` movidos a `reglas/universal/errores/`, módulo `sarif.rs` y fixtures nuevos. `Cargo.toml` conserva la adaptación autónoma.

Al actualizar `sentinela-core` en el repo `sentinela`, sincronizar `src/`, `build.rs` y `tests/fixtures/` en esta carpeta y correr `sentinela check` + `sentinela test`.
