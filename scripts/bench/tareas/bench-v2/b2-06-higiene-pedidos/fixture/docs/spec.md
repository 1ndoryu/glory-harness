# Especificación de procesar_pedido

Firma: `procesar_pedido(pedido, repositorio=None)`.

Entrada:
- `pedido` dict con `cliente` (str no vacío), `lineas` (lista no vacía de
  `{'sku': str, 'cantidad': int > 0, 'precio': número >= 0}`) y `descuento`
  opcional (número entre 0 y 100, por defecto 0).
- Cualquier entrada inválida lanza `ErrorPedido` con mensaje claro.

Salida:
- dict `{'cliente', 'subtotal', 'descuento', 'total', 'estado': 'confirmado'}`.
- `subtotal = round(sum(cantidad * precio), 2)`.
- `descuento = round(calcular_descuento(subtotal, porcentaje), 2)`.
- `total = round(subtotal - descuento, 2)`.
- Si se pasa `repositorio`, llamar `repositorio.guardar(resultado)`.
- Llamar `auditoria.registrar('pedido_confirmado', cliente=..., total=...)`.

Higiene obligatoria: sin `NotImplementedError`, sin `TODO`, sin `except: pass`
ni `except Exception: pass`; reutilizar `validar_pedido`, `calcular_descuento`
y `auditoria.registrar` en vez de duplicar lógica.
