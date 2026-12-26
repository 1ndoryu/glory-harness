# Especificación de calcular_metricas

Firma: `calcular_metricas(ventas)`.

- `ventas`: lista no vacía de `{'producto': str no vacío, 'cantidad': int > 0,
  'precio': número >= 0}`.
- Cualquier entrada inválida (incluida lista vacía) lanza `ErrorMetricas`.
- Devuelve:
  - `total_unidades`: suma de cantidades.
  - `total_importe`: `round(sum(cantidad * precio), 2)`.
  - `productos`: lista ordenada por producto de
    `{'producto', 'unidades', 'importe'}` con importe redondeado a 2.
  - `ticket_medio`: `round(total_importe / len(ventas), 2)`.
- Llama `auditoria.registrar('metricas_calculadas', total_unidades=..., total_importe=...)`.
- Higiene obligatoria: sin `NotImplementedError`, sin `TODO`, sin
  `except: pass` ni `except Exception: pass`; reutilizar `validar_ventas`,
  `redondear` y `auditoria.registrar`.
