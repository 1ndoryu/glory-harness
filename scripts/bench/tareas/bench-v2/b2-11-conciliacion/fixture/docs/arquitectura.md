# Arquitectura

- `publico/`: contrato congelado para consumidores externos.
- `servicios/`: lógica interna de conciliación.
- `datos/`: extractos y libros de ejemplo.
- `config/`: tolerancia y moneda.

`servicios.conciliacion.conciliar` debe usar `normalizador.normalizar_monto`
y `auditoria.registrar_conciliacion`; no debe tocar `publico/` ni `datos/`.
