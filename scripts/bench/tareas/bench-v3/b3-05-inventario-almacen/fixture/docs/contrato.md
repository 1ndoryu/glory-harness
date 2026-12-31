# Contrato de `almacen`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `src/errores.rs`:
  `pub enum ErrorAlmacen { Campos { linea: usize }, Codigo { linea: usize }, Pasillo { linea: usize }, Cantidad { linea: usize }, Minimo { linea: usize }, Duplicado { linea: usize } }`
  (deriva `Debug, Clone, PartialEq, Eq`).
- `src/modelo.rs`:
  `pub struct Existencia { pub codigo: String, pub codigo_original: String, pub pasillo: String, pub cantidad: u32, pub minimo: u32 }`
  (deriva `Debug, Clone, PartialEq, Eq`).
- `src/lib.rs` debe conservar los re-export `pub use errores::ErrorAlmacen;`
  y `pub use modelo::Existencia;`, y las firmas públicas:
  `pub fn cargar_existencias(texto: &str) -> Result<Vec<Existencia>, ErrorAlmacen>`,
  `pub fn listar_reposicion(existencias: &[Existencia]) -> Vec<String>` y
  `pub fn formatear_existencias(existencias: &[Existencia]) -> String`.

## `cargar_existencias(texto)`

- `texto` se divide en líneas por `\n`; un `\r` al final de cada línea se
  ignora y un `\n` final no crea una línea adicional. La numeración empieza en
  1 y cuenta todas las líneas, incluidas las vacías.
- Cada línea se recorta con `trim()`. Si queda vacía se ignora sin error.
- Se divide por `;` y se recorta cada campo con `trim()`. Debe haber
  exactamente 4 campos; si no, `Err(ErrorAlmacen::Campos { linea })`.
- Validaciones, en este orden de prioridad (se devuelve el primer fallo):
  1. `codigo` (campo 1): no vacío tras recortar y formado solo por caracteres
     ASCII alfanuméricos (`A-Z`, `a-z`, `0-9`) o guion `-` (el guion se
     permite en cualquier posición). `codigo_original` = campo recortado tal
     cual; `codigo` = mayúsculas ASCII (`a-z` → `A-Z`) del campo recortado.
     Si no cumple, `Err(ErrorAlmacen::Codigo { linea })`.
  2. `pasillo` (campo 2): no vacío tras recortar (si no,
     `Err(ErrorAlmacen::Pasillo { linea })`). Se normaliza a minúsculas ASCII
     (`A-Z` → `a-z`; el resto de caracteres se conserva sin cambios) con toda
     secuencia de espacios en blanco colapsada a un único espacio `" "`.
     Ejemplo: `"  Pasillo   Norte "` → `"pasillo norte"`. No se conserva el
     texto original.
  3. `cantidad` (campo 3): no vacío, solo dígitos ASCII `0-9` (sin signos,
     espacios ni puntos), interpretado en base 10 (ceros a la izquierda
     aceptados) y con valor entre 0 y 100000, ambos inclusive. Cualquier
     incumplimiento (incluido desbordamiento) devuelve
     `Err(ErrorAlmacen::Cantidad { linea })`.
  4. `minimo` (campo 4): mismas reglas que `cantidad`; si falla,
     `Err(ErrorAlmacen::Minimo { linea })`.
  5. `Duplicado`: si el `codigo` normalizado ya apareció en una línea válida
     anterior del mismo texto, `Err(ErrorAlmacen::Duplicado { linea })`. La
     comparación usa el código normalizado (`"ab-1"` y `"AB-1"` duplican). Los
     errores de formato de los puntos 1–4 tienen prioridad sobre `Duplicado`.
- Las líneas válidas se acumulan en un `Vec<Existencia>` en orden de entrada.
  Un texto vacío o solo con líneas en blanco devuelve `Ok(vec![])`.

## `listar_reposicion(existencias) -> Vec<String>`

Devuelve un `Vec<String>` nuevo sin modificar `existencias`.

- Incluye una entrada por cada existencia con `cantidad < minimo` (las de
  `cantidad >= minimo` no aparecen); el valor es su `codigo` (el normalizado).
- Orden: faltante (`minimo - cantidad`) descendente y, a igual faltante,
  `codigo` ascendente (orden de cadenas de Rust).
- `existencias` vacío devuelve un `Vec` vacío.

## `formatear_existencias(existencias) -> String`

Devuelve un único `String` y no modifica `existencias`.

- Si `existencias` está vacío devuelve `""` (cadena vacía, sin cabecera).
- Si no: cabecera `codigo|pasillo|cantidad|minimo` y una fila por existencia,
  unidas con `"\n"` y sin salto de línea final.
- Filas ordenadas de forma ascendente por la tupla
  `(codigo, pasillo, cantidad, minimo)` (orden de cadenas de Rust y orden
  numérico de los enteros).
- Cada fila usa `codigo` y `pasillo` normalizados:
  `codigo|pasillo|cantidad|minimo`.
