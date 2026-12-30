# Contrato de `reservas`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `src/errores.ts`: `export class ErrorReserva extends Error` con propiedad
  `readonly linea: number` y constructor `(linea: number, detalle = "")`.
- `src/modelo.ts`:
  `export interface Reserva { sala: string; salaOriginal: string; fecha: string; horas: number; responsable: string }`.
- `src/agenda.ts` debe exportar
  `cargarReservas(lineas: string[]): Reserva[]` y
  `formatearAgenda(reservas: Reserva[]): string`.

## `cargarReservas(lineas)`

`lineas` es un arreglo de cadenas. Se numera cada elemento desde 1 (índice
+ 1); las líneas en blanco cuentan para la numeración.

Para cada elemento:

1. Se recorta con `trim()`. Si queda vacío, se ignora sin error.
2. Se divide por `,` y se recorta cada campo con `trim()`. Debe haber
   exactamente 4 campos; si no, se lanza `ErrorReserva` con `linea` = número
   de línea.
3. `sala` (campo 1):
   - no vacía tras recortar (si no, `ErrorReserva`);
   - `salaOriginal` = campo recortado tal cual (conserva mayúsculas y
     espacios internos);
   - `sala` = normalizado: minúsculas (`A-Z` → `a-z`) y toda secuencia de
     espacios internos colapsada a un único espacio `" "`.
     Ejemplo: `"  Sala   Norte "` → `salaOriginal = "Sala   Norte"`,
     `sala = "sala norte"`.
4. `fecha` (campo 2): debe tener exactamente el formato `YYYY-MM-DD` (4
   dígitos ASCII, `-`, 2 dígitos, `-`, 2 dígitos) y ser una fecha real del
   calendario gregoriano (mes 1..12; día 1..días del mes; año bisiesto si es
   divisible por 4 y no por 100, o divisible por 400). Ejemplos válidos:
   `2024-02-29`, `2026-12-31`; inválidos: `2025-02-29`, `2026-02-30`,
   `2026-13-01`, `2026-1-05`, `2026/01/05`. Inválida → `ErrorReserva`.
5. `horas` (campo 3): solo dígitos ASCII `0-9`, no vacío (sin signos, puntos
   ni espacios); se interpreta en base 10 (ceros a la izquierda aceptados:
   `"03"` → 3). Rango válido: `1 <= horas <= 12`. Formato o rango inválido →
   `ErrorReserva`.
6. `responsable` (campo 4): no vacío tras recortar; se conserva tal cual
   (mayúsculas y espacios internos no se tocan). Vacío → `ErrorReserva`.

Devuelve un arreglo `Reserva[]` en orden de entrada, con exactamente las
cinco propiedades `sala`, `salaOriginal`, `fecha`, `horas`, `responsable`.
Un arreglo vacío o solo con líneas en blanco devuelve `[]`.

Todos los errores de contrato lanzan exactamente `ErrorReserva` (la clase de
`src/errores.ts`), con `linea` igual al número 1-based; no se lanzan
`TypeError`, `RangeError` ni `Error` genéricos.

## `formatearAgenda(reservas) -> string`

Devuelve **una sola cadena** (no un arreglo) y no modifica el arreglo
recibido.

- Si `reservas` está vacío devuelve `""` (sin cabecera).
- Si no, cabecera `sala|fecha|horas|responsable` y una fila por reserva,
  unidas con `"\n"` y **sin salto de línea final**.
- Filas ordenadas de forma ascendente por `(fecha, sala, horas, responsable)`:
  `fecha`, `sala` y `responsable` se comparan como cadenas por code unit
  (operador `<` de JavaScript) y `horas` numéricamente.
- Cada fila usa `sala` (la normalizada), no `salaOriginal`:
  `sala|fecha|horas|responsable`.
