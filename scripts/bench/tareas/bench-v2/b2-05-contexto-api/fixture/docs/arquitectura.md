# Arquitectura

- `publico/`: contrato congelado para consumidores externos.
- `servicios/`: lógica interna; puede cambiar.
- `config/`: ajustes de moneda y formatos.
- `datos/`: ejemplos para pruebas manuales.

`servicios.reportes.exportar_reporte` debe usar `servicios.ventas.agrupar_ventas`
y `servicios.exportadores`; no debe tocar `publico/`.
