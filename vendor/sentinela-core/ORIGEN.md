# Origen de `sentinela-core` vendorizado

Copia vendorizada de `sentinela/crates/sentinela-core` (MIT OR Apache-2.0) para que `glory-harness` compile sin depender de un checkout hermano (Colab, CI y clones independientes). El `Cargo.toml` se adaptó a paquete autónomo (sin `workspace = true`); el código fuente no se modifica.

Sincronizaciones:

- V57: `sentinela` `894db34`.
- V64: base `eabcfa1` + rama `gh/py-core` (`1d3dc15`, SG-213 F1-F2: análisis de Python). Se copiaron `src/`, `build.rs` y `tests/fixtures/` (normalizados a LF); `Cargo.toml` conserva la adaptación autónoma y la versión quedó alineada en `1.0.0`.
- V69: `gh/py-core` `9e9ccbd` (falso positivo de `error-silenciado` en el `except: pass` de una aserción con `else: raise`). Solo cambia `src/reglas/universal/error_silenciado.rs`.
- V82: `main` `5b983db` (incluye `gh/py-core` `9e9ccbd` ya fusionado). Se copiaron `src/`, `build.rs` y `tests/` completos (normalizados a LF): reglas `except-desnudo` y UI para `.ts`/fábricas DOM (`fabricas.rs`, `primitiva_nativa.rs`), ajustes en `archivo-truncado`, `error-silenciado`/`error-enmascarado` movidos a `reglas/universal/errores/`, módulo `sarif.rs` y fixtures nuevos. `Cargo.toml` conserva la adaptación autónoma.
- V157: `main` `6f5cf98` (V156: regla `supresion-sin-uso`, `promesa-flotante`, reglas de Python en `reglas/universal/python/` (`subprocess-shell`, `comparacion-none`), campo `reemplazo` en `Hallazgo` y `alias_de` en `reglas/apoyo.rs`) + `13bbeb3` (`base_sin_convenciones_fuera_del_modulo_de_protocolo` se salta solo en la copia vendorizada, que no trae `sentinela-base`). Se copiaron `src/`, `build.rs` y `tests/` completos (normalizados a LF); `Cargo.toml` conserva la adaptación autónoma.
- V102: `main` `f63ee48` (V185 de `sentinela`: campo `seguridad` en `Hallazgo` con `--fix-inseguro` (H159), regla portátil de secretos con ruta exacta y explicación de traza/regla (H153, V176–V181), `memoria` con mínimo de 20 corridas y test de `<select>` JSX; `comparacion-none` marca su receta como `Seguro`). Se copiaron `src/`, `build.rs` y `tests/` completos (normalizados a LF); `Cargo.toml` conserva la adaptación autónoma.

Al actualizar `sentinela-core` en el repo `sentinela`, sincronizar `src/`, `build.rs` y `tests/fixtures/` en esta carpeta y correr `sentinela check` + `sentinela test`.
