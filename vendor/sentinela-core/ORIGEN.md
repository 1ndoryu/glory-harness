# Origen de `sentinela-core` vendorizado

Copia vendorizada de `sentinela/crates/sentinela-core` (sincronizada en `sentinela` `894db34`, V57; `MIT OR Apache-2.0`) para que `glory-harness` compile sin depender de un checkout hermano (Colab, CI y clones independientes). El `Cargo.toml` se adaptó a paquete autónomo (sin `workspace = true`); el código fuente no se modifica.

Al actualizar `sentinela-core` en el repo `sentinela`, sincronizar `src/`, `build.rs` y `tests/fixtures/` en esta carpeta y correr `sentinela check` + `sentinela test`.
