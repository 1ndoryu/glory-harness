# Contrato de `plantillas`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `src/modelo.ts`:
  - `export type MotivoPlantilla = "vacio" | "nombre_invalido" | "sin_cerrar" | "cierre_suelto" | "desconocida";`
  - `export type DatosPlantilla = Record<string, string>;`
- `src/errores.ts`: `export class ErrorPlantilla extends Error` con
  `readonly motivo: MotivoPlantilla`, `readonly posicion: number`,
  `name = "ErrorPlantilla"` y mensaje exacto
  `` `${motivo} en ${posicion}` ``.
- Firmas públicas en `src/plantilla.ts`:
  - `export function renderizarPlantilla(plantilla: string, datos: DatosPlantilla): string`
  - `export function listarClaves(plantilla: string): string[]`

## Sintaxis de marcadores

- La plantilla es una cadena cualquiera; se recorre de izquierda a derecha
  buscando la primera aparición de `{{` o `}}`.
- Un `}}` que aparece antes que cualquier `{{` pendiente es un cierre suelto:
  `ErrorPlantilla("cierre_suelto", posicion)` con `posicion` = índice del
  primer `}` del par.
- Al encontrar `{{` en la posición `i`:
  - Se busca el primer `}}` posterior (a partir de `i + 2`). Si no existe,
    `ErrorPlantilla("sin_cerrar", i)`.
  - El texto entre `{{` y `}}` es el nombre en bruto; se recorta con
    `trim()`. Si queda vacío, `ErrorPlantilla("vacio", i)`.
  - Si el nombre recortado no coincide exactamente con
    `[A-Za-z_][A-Za-z0-9_]*` (solo ASCII: primera letra ASCII o `_`, luego
    letras ASCII, dígitos ASCII o `_`), `ErrorPlantilla("nombre_invalido", i)`.
    En particular, un nombre no puede contener `{`, `}`, espacios internos,
    guiones ni caracteres no ASCII.
  - Un marcador válido ocupa desde `i` hasta el `}}` inclusive y no se anida:
    el nombre termina en el primer `}}` posterior a `i`.
- La `posicion` de todo error de marcador es el índice `i` del `{{` que lo
  abrió. Los índices son posiciones de cadena de JavaScript (unidades UTF-16,
  0-based): un emoji cuenta como 2.
- Todo el texto fuera de marcadores se copia literal (incluidos saltos de
  línea, `{` o `}` sueltos que no formen `{{` ni `}}`).

## `renderizarPlantilla(plantilla, datos) -> string`

- Devuelve una cadena nueva y no modifica `plantilla` ni `datos`.
- **Prioridad de errores:** primero se valida la sintaxis de toda la plantilla
  (`vacio`, `nombre_invalido`, `sin_cerrar`, `cierre_suelto`) en el orden del
  recorrido de izquierda a derecha; si hay algún error de sintaxis se lanza
  ese error aunque un marcador anterior tenga una clave desconocida. Solo si
  la sintaxis es válida se resuelven las claves.
- Cada marcador válido se sustituye por `datos[nombre]` si
  `Object.hasOwn(datos, nombre)` es verdadero. Si la clave no es propia de
  `datos` (aunque exista en el prototipo, como `constructor` o `toString`),
  `ErrorPlantilla("desconocida", posicion)` con la posición del `{{`; se
  lanza el primer marcador desconocido en orden de izquierda a derecha.
- El valor se inserta tal cual (cadena literal): no se reinterpreta, no se
  expande aunque contenga `{{...}}` y puede ser `""`. Las claves de `datos`
  que la plantilla no usa se ignoran.
- Plantilla vacía `""` devuelve `""`; una plantilla sin marcadores devuelve
  la misma cadena.
- Cualquier fallo lanza exactamente `ErrorPlantilla` (nunca `TypeError` ni
  otra clase).

## `listarClaves(plantilla) -> string[]`

- Recorre la plantilla con las mismas reglas de sintaxis y lanza los mismos
  errores de sintaxis (`vacio`, `nombre_invalido`, `sin_cerrar`,
  `cierre_suelto`) en el mismo orden y con la misma `posicion`. No consulta
  `datos`: `desconocida` no aplica aquí.
- Devuelve un arreglo nuevo (`string[]`) con el nombre recortado de cada
  marcador válido, sin repetir: solo la primera aparición de cada nombre, en
  orden de izquierda a derecha. Ejemplo: `"{{a}} {{b}} {{a}}"` →
  `["a", "b"]`. Sin marcadores → `[]`.
