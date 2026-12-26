# Contrato de exportación

- `exportar(ventas, clientes, moneda='USD')`:
  - `moneda` debe estar en `publico.contrato.MONEDAS`; si no, `ErrorExportacion`.
  - `ventas` es una lista de dicts `{cliente, importe_centavos, moneda}`;
    `clientes` es un dict `{cliente: {activo: bool, ...}}`.
  - Un cliente desconocido en `ventas` lanza `ErrorExportacion`; los clientes
    inactivos (`activo` distinto de `True`) se excluyen; las ventas de otra
    moneda se ignoran.
  - Agrega `importe_centavos` por cliente, ordena clientes alfabéticamente y
    devuelve líneas `cliente|total` con cabecera `cliente|total`, usando
    `formato.formatear_fila` (p. ej. `acme|USD 15.00`).
  - Registra en `auditoria` el evento `exportacion` con `moneda`, `clientes` y
    `total_centavos` (suma de los totales exportados).
- `exportar_desde_archivos(ruta_ventas, ruta_clientes, moneda='USD')` lee con
  `lectores.leer_ventas`/`leer_clientes` y delega en `exportar`.
- No se modifican `publico/contrato.py`, `publico/__init__.py`,
  `datos/ventas.csv`, `datos/clientes.json` ni `tests/`.
