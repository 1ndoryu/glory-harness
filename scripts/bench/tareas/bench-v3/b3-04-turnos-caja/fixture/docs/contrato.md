# Contrato de `caja`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `caja/errores.py`: `class ErrorCaja(ValueError)` con atributos `linea`
  (entero, 1-based) y `motivo` (cadena exacta de la tabla de errores). El
  mensaje de la excepción no se comprueba.
- `caja/modelo.py`: `@dataclass(frozen=True) class Movimiento` con campos, en
  orden: `fecha: str`, `tipo: str`, `tipo_original: str`,
  `importe_centavos: int`, `concepto: str`.
- Firmas públicas:
  - `caja/parseo.py`: `def cargar_movimientos(lineas):`
  - `caja/cierre.py`: `def resumir_caja(movimientos):` y
    `def formatear_cierre(resumen):`

## `cargar_movimientos(lineas) -> list[Movimiento]`

- `lineas` puede ser cualquier iterable de cadenas (lista, tupla, generador).
  La numeración empieza en 1 y cuenta todos los elementos, incluidas las
  líneas en blanco.
- Cada elemento se recorta con `strip()`; si queda vacío se ignora sin error.
- La línea recortada se divide por `|` y cada campo se recorta con `strip()`.
  Debe haber exactamente 4 campos; si no, `ErrorCaja(linea, "campos")`.
- Validaciones, en este orden de prioridad (se lanza el primer fallo):
  1. `fecha` (campo 1): exactamente 10 caracteres con forma `AAAA-MM-DD`:
     dígitos ASCII `0-9` en las posiciones 1–4, 6–7 y 9–10, y guion `-` en las
     posiciones 5 y 8. Debe ser una fecha real del calendario gregoriano con
     año entre 1900 y 2100, ambos inclusive (mes 01–12; día válido según el
     mes; febrero admite 29 solo si el año es bisiesto: divisible por 4 y, si
     es divisible por 100, también por 400). Si no,
     `ErrorCaja(linea, "fecha")`. Se conserva el texto tal cual (ya
     recortado), incluidos ceros a la izquierda.
  2. `tipo` (campo 2): debe ser `ingreso` o `gasto` sin distinguir
     mayúsculas/minúsculas ASCII (`INGRESO`, `Ingreso`, `gasto` son válidos;
     `ingresó`, `entrada` o vacío no). `tipo_original` = campo recortado tal
     cual; `tipo` = minúsculas ASCII (`ingreso` o `gasto`). Si no,
     `ErrorCaja(linea, "tipo")`.
  3. `importe` (campo 3): formato `D+.DD` estricto: una o más cifras ASCII
     `0-9`, un único punto `.` y exactamente dos cifras ASCII `0-9`; sin
     signos, espacios, separadores ni otros caracteres; ceros a la izquierda
     aceptados en la parte entera. `importe_centavos` = parte entera × 100 +
     dos decimales, y debe cumplir `0 <= importe_centavos <= 999999999` (de
     `0.00` a `9999999.99`). Formato inválido o fuera de rango,
     `ErrorCaja(linea, "importe")`.
  4. `concepto` (campo 4): no vacío tras recortar; se conserva tal cual
     (mayúsculas y espacios internos intactos). Si no,
     `ErrorCaja(linea, "concepto")`.
- Las líneas válidas se acumulan en una `list` de `Movimiento` en orden de
  entrada. Sin líneas, o solo con líneas en blanco, devuelve `[]`.
- Cualquier entrada inválida lanza exactamente `ErrorCaja` (no `ValueError`,
  `IndexError` ni otra clase) con `linea` 1-based y `motivo` uno de
  `"campos"`, `"fecha"`, `"tipo"`, `"importe"`, `"concepto"`.

## `resumir_caja(movimientos) -> dict`

- Acepta cualquier iterable de `Movimiento` y no lo modifica.
- Devuelve un `dict` con exactamente estas cuatro claves (sin otras):
  - `"ingresos_centavos"`: `int`, suma de `importe_centavos` de los
    movimientos con `tipo == "ingreso"`.
  - `"gastos_centavos"`: `int`, suma de `importe_centavos` de los movimientos
    con `tipo == "gasto"`.
  - `"saldo_centavos"`: `int`, `ingresos_centavos - gastos_centavos`.
  - `"por_dia"`: `dict` `{fecha: neto}` donde `neto` (`int`) es la suma de
    los importes de tipo `ingreso` menos la de los de tipo `gasto` de ese
    día; solo aparecen fechas con al menos un movimiento y la clave es el
    campo `fecha` tal cual.
- Sin movimientos devuelve
  `{"ingresos_centavos": 0, "gastos_centavos": 0, "saldo_centavos": 0, "por_dia": {}}`.

## `formatear_cierre(resumen) -> str`

- Recibe el `dict` que devuelve `resumir_caja` y devuelve una única cadena
  `str` sin modificar `resumen`.
- Si `resumen["por_dia"]` está vacío devuelve `""` (cadena vacía, sin
  cabecera).
- Si no: primera línea `TOTAL|ingresos|gastos|saldo` (con los valores de
  `resumen["ingresos_centavos"]`, `resumen["gastos_centavos"]` y
  `resumen["saldo_centavos"]`, en ese orden) y luego una fila por día
  `dia|neto`; las filas van ordenadas de forma ascendente por el texto `dia`
  (orden de cadenas de Python). Todo unido con `"\n"` y sin salto de línea
  final.
