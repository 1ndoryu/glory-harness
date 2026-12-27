# Reglas de descuentos

- `Cupon(tipo, valor, codigo)` es inmutable. `tipo` es `porcentaje` o `fijo`;
  `valor` es entero (no bool): porcentaje entre 0 y 100, fijo >= 0; `codigo` es
  string no vacío. `validar_cupon(cupon)` devuelve el cupón (con `codigo`
  normalizado con `strip()` y en mayúsculas) o lanza `ErrorDescuento`.
- `calcular_descuento(subtotal_centavos, cupones)`:
  - `subtotal_centavos` entero >= 0 (no bool); `cupones` es cualquier iterable
    de hasta 2 cupones (se consume una sola vez); no se permiten dos cupones
    del mismo tipo ni códigos duplicados (comparados tras `strip()` sin
    distinguir mayúsculas/minúsculas).
  - Primero se aplican los cupones `fijo` (suma, sin bajar el subtotal de 0);
    luego el cupón `porcentaje` sobre el subtotal restante, redondeando
    half-up a centavos: `(base * valor + 50) // 100`.
  - Devuelve `{'subtotal', 'descuento', 'total', 'cupones'}` donde `cupones`
    lista los códigos normalizados en orden de aplicación (fijos y luego
    porcentaje).
  - Cualquier entrada inválida lanza `ErrorDescuento`.
- `aplicar_cupon(subtotal_centavos, cupon)` equivale a
  `calcular_descuento(subtotal_centavos, [cupon])`.
