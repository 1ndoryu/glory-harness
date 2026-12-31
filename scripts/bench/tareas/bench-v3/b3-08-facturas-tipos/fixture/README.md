# facturas

Crate pequeño sin dependencias con una versión antigua basada en cadenas
(`src/legado.rs`, correcta pero sin tipos) y la API tipada pendiente
(`src/lib.rs`): carga facturas `numero|fecha|estado|importe|cliente`, las
resume y formatea el resumen. La especificación completa está en
`docs/contrato.md`.

Los tests visibles fallan con el código actual: `cargo test` (desde esta
carpeta).
