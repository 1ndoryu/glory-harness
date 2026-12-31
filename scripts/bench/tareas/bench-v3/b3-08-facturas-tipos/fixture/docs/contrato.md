# Contrato de `facturas`

Especificación completa; los tests ocultos solo comprueban lo que dice aquí.
`src/legado.rs` es la versión antigua basada en cadenas: funciona y sirve de
referencia de comportamiento, pero la API evaluada es la tipada de `src/lib.rs`.

## Tipos dados (no modificar)

- `src/errores.rs`:
  `pub enum ErrorFactura { Campos { linea: usize }, Numero { linea: usize }, Fecha { linea: usize }, Estado { linea: usize }, Importe { linea: usize }, Cliente { linea: usize } }`
  (deriva `Debug, Clone, PartialEq, Eq`).
- `src/modelo.rs`:
  `pub enum Estado { Emitida, Pagada, Anulada }` con
  `impl Estado { pub fn como_texto(&self) -> &'static str }` (`"emitida"`,
  `"pagada"`, `"anulada"`).
  `pub struct Factura { pub numero: String, pub fecha: String, pub estado: Estado, pub importe_centavos: u32, pub cliente: String }`.
  `pub struct Resumen { pub total_centavos: u32, pub por_cliente: Vec<(String, u32)> }`.
  (todos derivan `Debug, Clone, PartialEq, Eq`).
- `src/lib.rs` debe conservar los re-export `pub use errores::ErrorFactura;`
  y `pub use modelo::{Estado, Factura, Resumen};`, y las firmas públicas:
  `pub fn cargar_facturas(texto: &str) -> Result<Vec<Factura>, ErrorFactura>`,
  `pub fn resumir_facturas(facturas: &[Factura]) -> Resumen` y
  `pub fn formatear_resumen(resumen: &Resumen) -> String`.
  Puedes añadir módulos o funciones privadas; `src/legado.rs` puede quedarse
  como está o eliminarse (no se evalúa).

## `cargar_facturas(texto)`

- `texto` se divide en líneas por `\n`; un `\r` al final de cada línea se
  ignora y un `\n` final no crea una línea adicional. La numeración empieza en
  1 y cuenta todas las líneas, incluidas las vacías.
- Cada línea se recorta con `trim()`. Si queda vacía se ignora sin error.
- Se divide por `|` y se recorta cada campo con `trim()`. Debe haber
  exactamente 5 campos (`numero`, `fecha`, `estado`, `importe`, `cliente`); si
  no, `Err(ErrorFactura::Campos { linea })`.
- Validaciones, en este orden de prioridad (se devuelve el primer fallo):
  1. `numero` (campo 1): no vacío tras recortar; se conserva el texto tal cual
     (sin normalizar mayúsculas ni espacios internos). Si no,
     `Err(ErrorFactura::Numero { linea })`.
  2. `fecha` (campo 2): exactamente 10 caracteres ASCII con forma `AAAA-MM-DD`:
     dígitos `0-9` en las posiciones 1–4, 6–7 y 9–10 y guion `-` en las
     posiciones 5 y 8; fecha real del calendario gregoriano con año entre 2000
     y 2099, ambos inclusive (mes 01–12; día válido según el mes; febrero
     admite 29 solo si el año es bisiesto: divisible por 4 y, si es divisible
     por 100, también por 400). Se conserva tal cual. Si no,
     `Err(ErrorFactura::Fecha { linea })`.
  3. `estado` (campo 3): `emitida`, `pagada` o `anulada` sin distinguir
     mayúsculas/minúsculas ASCII (`EMITIDA`, `Pagada`, `aNuLaDa` valen) →
     `Estado::Emitida`, `Estado::Pagada`, `Estado::Anulada`. Cualquier otro
     valor (incluidos vacío, espacios internos o caracteres Unicode) es
     `Err(ErrorFactura::Estado { linea })`.
  4. `importe` (campo 4): no vacío y solo dígitos ASCII `0-9` (sin signos,
     espacios, puntos ni coma), ceros a la izquierda aceptados, valor entero
     entre 0 y 999_999_999, ambos inclusive → `importe_centavos`. Cualquier
     incumplimiento (incluido desbordamiento) es
     `Err(ErrorFactura::Importe { linea })`.
  5. `cliente` (campo 5): no vacío tras recortar; se conserva tal cual
     (mayúsculas y espacios internos intactos). Si no,
     `Err(ErrorFactura::Cliente { linea })`.
- Las líneas válidas se acumulan en un `Vec<Factura>` en orden de entrada. No
  hay validación de duplicados: dos facturas con el mismo `numero` son
  válidas. Un texto vacío o solo con líneas en blanco devuelve `Ok(vec![])`.
- Ninguna entrada inválida puede provocar un pánico (incluidos campos con
  caracteres Unicode o multibyte): siempre `Err(ErrorFactura)` con la variante
  exacta y `linea` 1-based.

## `resumir_facturas(facturas) -> Resumen`

Devuelve un `Resumen` nuevo sin modificar `facturas`.

- Solo cuentan las facturas con estado distinto de `Estado::Anulada`
  (`Emitida` y `Pagada` suman).
- `total_centavos`: suma de `importe_centavos` de las facturas que cuentan
  (`0` si no hay ninguna). Las sumas de las entradas de prueba caben en `u32`.
- `por_cliente`: un `(cliente, suma)` por cada `cliente` con al menos una
  factura que cuente (aunque su suma sea `0`); los clientes con solo facturas
  anuladas no aparecen. Orden ascendente por `cliente` (orden de `String` de
  Rust, comparación byte a byte de UTF-8). Sin facturas que cuenten devuelve
  `Resumen { total_centavos: 0, por_cliente: vec![] }`.

## `formatear_resumen(resumen) -> String`

- Devuelve un `String` nuevo sin modificar `resumen`.
- Si `resumen.por_cliente` está vacío devuelve `""` (aunque `total_centavos`
  no sea 0).
- Si no: primera línea `TOTAL|{total_centavos}` y, a continuación, una línea
  `{cliente}|{suma}` por cada elemento de `resumen.por_cliente` en el orden
  dado (no reordena). Las líneas se unen con `"\n"` y sin salto de línea
  final.
