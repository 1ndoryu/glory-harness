# Contrato de `tarifas`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.

## Tipos dados (no modificar)

- `src/errores.rs`:
  `pub enum ErrorTarifa { LineaInvalida { numero: usize }, RangoInvalido { numero: usize } }`
  (deriva `Debug, Clone, PartialEq, Eq`).
- `src/modelo.rs`:
  `pub struct Tramo { pub zona: String, pub zona_original: String, pub desde: u32, pub hasta: u32, pub precio_centavos: u32 }`
  (deriva `Debug, Clone, PartialEq, Eq`).
- `src/lib.rs` debe conservar los re-export `pub use errores::ErrorTarifa;` y
  `pub use modelo::Tramo;`, y las firmas públicas:
  `pub fn cargar_tramos(texto: &str) -> Result<Vec<Tramo>, ErrorTarifa>` y
  `pub fn formatear_tramos(tramos: &[Tramo]) -> String`.

## `cargar_tramos(texto)`

- `texto` se divide en líneas por `\n`; un `\r` al final de cada línea se
  ignora y un `\n` final no crea una línea adicional. La numeración empieza en
  1 y cuenta todas las líneas, incluidas las vacías.
- Cada línea se recorta con `trim()`. Si queda vacía se ignora sin error.
- Se divide por `,` y se recorta cada campo con `trim()`. Debe haber
  exactamente 4 campos; si no, `Err(ErrorTarifa::LineaInvalida { numero })`.
- `zona` (campo 1): no vacía tras recortar (si no, `LineaInvalida`).
  - `zona_original` = campo recortado tal cual (conserva mayúsculas y
    espacios internos).
  - `zona` = minúsculas (`A-Z` → `a-z`) con toda secuencia de espacios
    internos colapsada a un único espacio `" "`.
    Ejemplo: `"  Norte   Alto "` → `zona_original = "Norte   Alto"`,
    `zona = "norte alto"`.
- `desde`, `hasta` y `precio_centavos`: cada campo, tras recortar, debe ser
  no vacío y contener solo dígitos ASCII `0-9` (sin signos, espacios ni
  puntos) y caber en `u32`; si no, `Err(ErrorTarifa::LineaInvalida { numero })`.
  Se interpretan en base 10 (ceros a la izquierda aceptados).
- Rangos (tras parsear los tres números):
  - `desde >= 1` (cero no es válido);
  - `desde < hasta`;
  - `precio_centavos <= 100_000_000` (cero sí es válido).
  Cualquier incumplimiento devuelve `Err(ErrorTarifa::RangoInvalido { numero })`.
  Los errores de formato (`LineaInvalida`) tienen prioridad sobre los de rango.
- Las líneas válidas se acumulan en un `Vec<Tramo>` en orden de entrada. Un
  texto vacío o solo con líneas en blanco devuelve `Ok(vec![])`.

## `formatear_tramos(tramos) -> String`

Devuelve un único `String` y no modifica `tramos`.

- Si `tramos` está vacío devuelve `""` (cadena vacía, sin cabecera).
- Si no, cabecera `zona|desde|hasta|precio_centavos` y una fila por tramo,
  unidas con `"\n"` y sin salto de línea final.
- Filas ordenadas de forma ascendente por la tupla
  `(zona, desde, hasta, precio_centavos)` (comparación de cadenas de Rust y
  orden numérico de los enteros).
- Cada fila usa `zona` (la normalizada), no `zona_original`:
  `zona|desde|hasta|precio_centavos`.
