# Contrato de importes

- Todos los importes se calculan con `Decimal`.
- Redondeo: `ROUND_HALF_UP` a 2 decimales.
- `calcular_total(lineas, descuento='0', moneda='EUR')` devuelve `Decimal`.
- `crear_factura` devuelve `total` como cadena con 2 decimales (`'9.00'`).
- No se aceptan `float` ni `bool` en la API nueva: lanzar `TypeError`.
- Monedas soportadas: `EUR`, `USD`; otra lanza `ValueError`.
