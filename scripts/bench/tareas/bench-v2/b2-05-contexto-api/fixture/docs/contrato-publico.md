# Contrato de exportar_reporte

Firma: `exportar_reporte(filas_ventas, inventario, formato='csv')`.

- `filas_ventas`: lista de `{'producto': str, 'cantidad': int}`.
- `inventario`: dict `producto -> precio` (int/float).
- Agrupa cantidades por producto.
- Ordena los productos alfabéticamente.
- Si un producto no está en inventario: `ValueError` con `desconocido` en el mensaje.
- `formato='csv'`: cabecera `producto,cantidad,total` y total con 2 decimales; termina en `\n`.
- `formato='json'`: lista JSON de objetos `{'producto', 'cantidad', 'total'}` con total numérico redondeado a 2 decimales.
- Cualquier otro formato: `ValueError`.
- Restricción: no modificar `publico/contrato.py` ni `publico/__init__.py`.
