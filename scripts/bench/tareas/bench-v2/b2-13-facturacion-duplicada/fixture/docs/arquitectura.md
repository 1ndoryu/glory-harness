# Contrato de facturación

- `crear(factura_id, cliente, monto_centavos)` crea la factura en estado
  `pendiente`, la guarda y audita `factura_creada`. **No cobra**: el cobro
  ocurre al reintentar/pagar.
- `reintentar(factura_id)` cobra una sola vez por `factura_id` (aunque el
  proceso haya muerto después de cobrar y antes de marcar `pagada`), marca la
  factura como `pagada` y audita `factura_pagada` una sola vez.
- Si la factura ya está `pagada`, `reintentar` devuelve la factura sin cobrar
  ni auditar de nuevo.
- `PasarelaCobro.cobrar` es idempotente por `factura_id`: dos llamadas con el
  mismo id devuelven el mismo cobro y `listar()` solo muestra uno, ordenado por
  `factura_id`.
- `crear` con un id existente lanza `ValueError` sin cobrar ni auditar.
- `reintentar` con un id inexistente lanza `KeyError`.
