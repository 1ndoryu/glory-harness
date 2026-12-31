# Contrato de `agenda`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `agenda/errores.py`: `class ErrorAgenda(ValueError)` con atributos `linea`
  (entero, 1-based) y `motivo` (cadena exacta de la tabla de errores). El
  mensaje de la excepción no se comprueba.
- `agenda/modelo.py`: `@dataclass(frozen=True) class Cita` con campos, en
  orden: `fecha: str`, `inicio: int`, `fin: int`, `sala: str`, `titulo: str`.
  `inicio` y `fin` son minutos desde medianoche (enteros).
- Firmas públicas:
  - `agenda/parseo.py`: `def cargar_citas(lineas):`
  - `agenda/solapes.py`: `def listar_solapes(citas):`
  - `agenda/formato.py`: `def formatear_agenda(citas):`

## `cargar_citas(lineas) -> list[Cita]`

- `lineas` puede ser cualquier iterable de cadenas (lista, tupla, generador).
  La numeración empieza en 1 y cuenta todos los elementos, incluidas las
  líneas en blanco.
- Cada elemento se recorta con `strip()`; si queda vacío se ignora sin error.
- La línea recortada se divide por `|` y cada campo se recorta con `strip()`.
  Debe haber exactamente 5 campos (`fecha`, `hora`, `duracion`, `sala`,
  `titulo`); si no, `ErrorAgenda(linea, "campos")`.
- Validaciones, en este orden de prioridad (se lanza el primer fallo):
  1. `fecha` (campo 1): exactamente 10 caracteres con forma `AAAA-MM-DD`:
     dígitos ASCII `0-9` en las posiciones 1–4, 6–7 y 9–10, y guion `-` en las
     posiciones 5 y 8. Debe ser una fecha real del calendario gregoriano con
     año entre 2000 y 2099, ambos inclusive (mes 01–12; día válido según el
     mes; febrero admite 29 solo si el año es bisiesto: divisible por 4 y, si
     es divisible por 100, también por 400). Si no,
     `ErrorAgenda(linea, "fecha")`. Se conserva el texto tal cual (ya
     recortado).
  2. `hora` (campo 2): exactamente 5 caracteres `HH:MM`: dígitos ASCII `0-9`
     en las posiciones 1–2 y 4–5, y `:` en la posición 3; `00 <= HH <= 23` y
     `00 <= MM <= 59`. `inicio = HH * 60 + MM`. Si no,
     `ErrorAgenda(linea, "hora")`.
  3. `duracion` (campo 3): una o más cifras ASCII `0-9` (sin signos, espacios,
     puntos ni otros caracteres; ceros a la izquierda aceptados), con valor
     entero entre 15 y 480, ambos inclusive, y múltiplo de 15. Si no,
     `ErrorAgenda(linea, "duracion")`. `fin = inicio + duracion`.
  4. `rango`: si `fin > 1440`, `ErrorAgenda(linea, "rango")` (la cita no puede
     cruzar la medianoche; `fin == 1440` es válido y representa las 24:00).
  5. `sala` (campo 4): no vacía tras recortar (si no,
     `ErrorAgenda(linea, "sala")`). Se normaliza: toda secuencia de espacios
     en blanco se colapsa en un único espacio `" "`, se recortan los extremos
     y solo las letras `a-z` pasan a `A-Z` (el resto de caracteres queda
     igual). Ejemplo: `"  Sala   Norte "` → `"SALA NORTE"`.
  6. `titulo` (campo 5): no vacío tras recortar; se conserva tal cual
     (mayúsculas y espacios internos intactos). Si no,
     `ErrorAgenda(linea, "titulo")`.
- Las líneas válidas se acumulan en una `list` de `Cita` en orden de entrada:
  `Cita(fecha, inicio, fin, sala, titulo)`. Sin líneas, o solo con líneas en
  blanco, devuelve `[]`.
- Cualquier entrada inválida lanza exactamente `ErrorAgenda` (no `ValueError`,
  `IndexError` ni otra clase) con `linea` 1-based y `motivo` uno de
  `"campos"`, `"fecha"`, `"hora"`, `"duracion"`, `"rango"`, `"sala"`,
  `"titulo"`.

## `listar_solapes(citas) -> list[tuple[int, int]]`

- Acepta cualquier iterable de `Cita` y no lo modifica (si es un generador,
  recórrelo una sola vez).
- Dos citas con índices `i < j` (0-based, en el orden de entrada) se solapan
  si y solo si: `fecha` igual, `sala` igual, `inicio_i < fin_j` y
  `inicio_j < fin_i` (intervalos semiabiertos: citas contiguas con
  `fin_i == inicio_j` no se solapan).
- Devuelve una `list` de tuplas `(i, j)` de `int` con `i < j`, ordenada de
  forma ascendente por `(i, j)`. Sin solapes devuelve `[]`.

## `formatear_agenda(citas) -> str`

- Acepta cualquier iterable de `Cita` y no lo modifica.
- Devuelve un `str`. Si no hay citas devuelve `""`.
- Si hay: una línea por cita, ordenadas de forma ascendente por
  `(fecha, inicio, sala, titulo)` (orden de cadenas de Python para `fecha`,
  `sala` y `titulo`; orden numérico para `inicio`).
- Cada línea: `fecha|sala|HH:MM-HH:MM|titulo`, donde `inicio` y `fin` se
  formatean con dos cifras (`HH = minutos // 60`, `MM = minutos % 60`; `fin`
  puede ser `24:00`). Las líneas se unen con `"\n"` y sin salto de línea
  final.
