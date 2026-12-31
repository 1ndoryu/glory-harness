# Contrato de `notas`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `src/errores.ts`: `export type MotivoNota = "campos" | "id" | "texto" | "etiquetas";`
  y `export class ErrorNota extends Error { readonly motivo: MotivoNota; readonly linea: number }`
  (el constructor fija `name = "ErrorNota"` y `message = "${motivo} en ${linea}"`).
- `src/modelo.ts`: `export type Nota = { id: number; texto: string; etiquetas: string[] };`
- Firmas públicas:
  - `src/notas.ts`: `export function cargarNotas(texto: string): Nota[]`,
    `export function listarNotas(notas: Nota[]): string`,
    `export function resumirNotas(notas: Nota[]): string`.
  - `src/cli.ts`: ejecutable con `node src/cli.ts listar <archivo>` o
    `node src/cli.ts resumen <archivo>`.
- No modifiques `package.json`, `src/errores.ts`, `src/modelo.ts`, `tests/`
  ni `docs/`.

## `cargarNotas(texto) -> Nota[]`

- `texto` se divide en líneas por `"\n"` (un `"\r"` al final de cada línea se
  elimina con `trim()`). La numeración empieza en 1 y cuenta todas las líneas,
  incluidas las vacías y las que solo tienen espacios.
- Cada línea se recorta con `trim()`; si queda vacía se ignora sin error.
- La línea recortada se divide por `|` y se recorta cada campo con `trim()`.
  Debe haber exactamente 3 campos (`id`, `texto`, `etiquetas`); si no,
  `ErrorNota("campos", linea)`.
- Validaciones, en este orden de prioridad (se lanza el primer fallo):
  1. `id` (campo 1): no vacío y solo dígitos ASCII `0-9` (sin signos, puntos,
     espacios ni otro carácter), valor entero entre 1 y 9999, ambos inclusive
     (ceros a la izquierda aceptados: `"007"` vale `7`), y sin repetir por
     valor entre las notas ya aceptadas (la comparación es por valor
     numérico: `"007"` y `"7"` duplican). Cualquier fallo es
     `ErrorNota("id", linea)`. La nota guarda el número (`7`, sin ceros a la
     izquierda).
  2. `texto` (campo 2): no vacío tras recortar; se conserva tal cual
     (mayúsculas y espacios internos intactos). Si no,
     `ErrorNota("texto", linea)`.
  3. `etiquetas` (campo 3): si está vacío tras recortar → `[]`. Si no, se
     divide por `,` y se recorta cada parte con `trim()`; cada parte debe ser
     no vacía y estar formada solo por caracteres `A-Z`, `a-z`, `0-9` o `-`
     (el guion se permite en cualquier posición). Se normaliza a minúsculas
     ASCII (`A-Z` → `a-z`) y se eliminan duplicados conservando la primera
     aparición. Si alguna parte falla,
     `ErrorNota("etiquetas", linea)`.
- Las notas válidas se acumulan en orden de entrada en un arreglo nuevo; cada
  `Nota` tiene su propio arreglo `etiquetas`. Texto vacío o solo con líneas en
  blanco devuelve `[]`.
- Nunca se lanza otra clase de excepción: cualquier entrada inválida lanza
  exactamente `ErrorNota` con `linea` 1-based y `motivo` uno de `"campos"`,
  `"id"`, `"texto"`, `"etiquetas"`.

## `listarNotas(notas) -> string`

No modifica `notas`.

- Si `notas` está vacío devuelve `""`.
- Si no: una línea por nota, ordenadas de forma ascendente por `id` numérico
  (`1`, `2`, `10`; no orden de texto), con forma `id|texto|et1,et2` donde
  `id` es el número sin ceros a la izquierda y las etiquetas van en el orden
  guardado en la nota, separadas por `,` (una nota sin etiquetas termina en
  `|`). Las líneas se unen con `"\n"` sin salto de línea final.
- Si dos notas tienen el mismo `id` se conserva su orden relativo.

## `resumirNotas(notas) -> string`

No modifica `notas`.

- Si `notas` está vacío devuelve `"TOTAL|0"`.
- Si no: primera línea `TOTAL|{n}` donde `n` es `notas.length`; a
  continuación, una línea `{etiqueta}|{conteo}` por cada etiqueta distinta
  presente en las notas, ordenadas de forma ascendente por texto JavaScript
  (comparación UTF-16, la del `sort()` por defecto de `Array`), donde
  `conteo` es el número de notas que contienen esa etiqueta (si una nota
  repite una etiqueta en su lista, cuenta una sola vez). Las líneas se unen
  con `"\n"` sin salto de línea final.

## `src/cli.ts` (terminal)

Uso: `node src/cli.ts listar <archivo>` o `node src/cli.ts resumen <archivo>`,
donde `<archivo>` es la ruta a un archivo de texto UTF-8 con una nota por
línea.

- Éxito: código de salida `0`; `stdout` es el resultado de `listarNotas` o
  `resumirNotas` seguido de un `"\n"`, salvo que el resultado sea `""`, en
  cuyo caso `stdout` queda vacío; `stderr` vacío.
- Error: código de salida `2`, `stdout` vacío y `stderr` exactamente una
  línea seguida de `"\n"`:
  - `uso: listar <archivo> | resumen <archivo>` si el comando no es `listar`
    ni `resumen` (sensible a mayúsculas) o la cantidad de argumentos no es 2
    (comando + archivo).
  - `error: archivo` si no se puede leer el archivo (no existe, es un
    directorio, sin permisos).
  - `error: linea N <motivo>` si `cargarNotas` lanza `ErrorNota`, con `N` =
    `linea` y `<motivo>` = `motivo`.
