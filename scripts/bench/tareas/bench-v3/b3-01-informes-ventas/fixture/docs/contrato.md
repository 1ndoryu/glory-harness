# Contrato de `informes`

Este documento es la especificación completa. Los tests ocultos comprueban
solo lo que dice aquí; no hay comportamientos implícitos.

## Tipos dados (no modificar)

- `informes/errores.py`: `ErrorInforme(ValueError)` con atributo `linea`
  (entero, 1-based) y `detalle` (cadena).
- `informes/modelo.py`: `@dataclass(frozen=True) Venta` con campos, en este
  orden: `region: str`, `region_original: str`, `producto: str`,
  `unidades: int`, `precio_centavos: int`.

## `cargar_ventas(lineas) -> list[Venta]`

`lineas` es cualquier iterable de cadenas (listas, tuplas o generadores). Se
numera cada elemento desde 1 en el orden del iterable (las líneas en blanco
también cuentan para la numeración).

Para cada elemento:

1. Se recorta con `strip()` (espacios, `\t`, `\r`, `\n`). Si queda vacío, se
   ignora sin error.
2. Se divide por `,` y se recorta cada campo con `strip()`. Debe haber
   exactamente 4 campos; si no, se lanza `ErrorInforme` con `linea` = número
   de la línea.
3. `region` (campo 1):
   - debe ser no vacío tras recortar; si no, `ErrorInforme`.
   - `region_original` = campo recortado tal cual (conserva mayúsculas y
     espacios internos).
   - `region` = normalizado: minúsculas (`A-Z` → `a-z`) y toda secuencia de
     espacios internos (uno o más) colapsada a un único espacio `" "`.
     Ejemplo: `"  Norte   Alto "` → `region_original = "Norte   Alto"`,
     `region = "norte alto"`.
4. `producto` (campo 2): debe ser no vacío tras recortar; si no,
   `ErrorInforme`. Se conserva tal cual (mayúsculas, minúsculas y espacios
   internos no se tocan).
5. `unidades` (campo 3): debe estar formado solo por dígitos ASCII `0-9`
   (no se admiten signos `+`/`-`, espacios, puntos ni otros caracteres). Se
   interpreta en base 10 (los ceros a la izquierda se aceptan: `"007"` → 7).
   Rango válido: `1 <= unidades <= 9999`. Fuera de rango o formato inválido →
   `ErrorInforme`.
6. `precio_centavos` (campo 4): solo dígitos ASCII `0-9`, base 10 (ceros a la
   izquierda aceptados). Rango válido: `0 <= precio_centavos <= 99999999`.
   Fuera de rango o formato inválido → `ErrorInforme`.
7. Si la línea es válida se añade una `Venta` con los cinco campos. El
   resultado es una `list` en el orden de entrada; una entrada vacía o sin
   líneas devuelve `[]`.

La excepción lanzada en cualquier error de contrato es exactamente
`ErrorInforme` (definida en `informes/errores.py`), con `linea` igual al
número de línea 1-based; no se lanzan `ValueError`, `TypeError` ni
`KeyError` sueltos.

## `resumir_por_region(ventas) -> dict[str, dict]`

`ventas` es cualquier iterable de `Venta`. Devuelve un `dict` cuya clave es
`venta.region` (la normalizada) y cuyo valor es exactamente un `dict` con
estas tres claves (ni más ni menos):

- `"unidades"`: `int`, suma de `unidades`.
- `"total_centavos"`: `int`, suma de `unidades * precio_centavos`.
- `"productos"`: `list[str]`, nombres distintos de `producto` (comparación
  exacta, sensible a mayúsculas: `"Cafe"` y `"cafe"` son distintos),
  ordenados de forma ascendente con el orden de cadenas de Python (`sorted`).

Las regiones sin ventas no aparecen. Sin ventas devuelve `{}`.

## `formatear_informe(resumen) -> str`

Devuelve **una sola cadena `str`** (no una lista de líneas) y no modifica
`resumen`.

- Si `resumen` está vacío (`{}`) devuelve la cadena vacía `""` (sin cabecera).
- En otro caso, la cadena tiene una cabecera y una fila por región, unidas
  con `"\n"` y **sin salto de línea final**:
  - Cabecera: `region|unidades|total_centavos|productos`
  - Filas ordenadas de forma ascendente por la clave `region` (orden de
    cadenas de Python).
  - Fila: `region|unidades|total_centavos|productos`, donde `productos` es
    `";".join(productos)`.
