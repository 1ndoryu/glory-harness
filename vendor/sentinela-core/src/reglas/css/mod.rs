/*! Reglas CSS: tokens, estilos en línea, valores literales, clases huérfanas y recetas locales.

[por que cuatro son de árbol y no de archivo] Cruzan archivos: un token se declara en un `.css` y
se usa en otro; una clase se define aquí y se consume en un componente. `Regla` solo recibe
`(ruta, vista)`, así que las resuelve el motor una vez por pasada, sobre un índice fundido.

[por que `indice` no es una regla] Es la pieza compartida que arma los hechos (tokens, clases,
usos, declaraciones). Cada regla decide qué mirar; si el índice fuera una regla, cuatro reglas
recalcularían lo mismo y la primera pasada del motor no tendría de dónde leer.

[por que estas cinco y no más] Es el subconjunto de `varsense` con valor real (tokens runtime,
portadores de clase, huérfanas). Las reglas de diseño por proyecto (botones de 2 px, modales) están
prohibidas por el plan: obligan a excepciones en cada repo y envejecen con el primer rediseño. */

pub mod clase_huerfana;
pub mod consumidores;
pub mod especificacion_diseno_local;
pub mod consumo;
pub mod indice;
pub mod inline_prohibido;
pub mod proveedores;
pub mod token_duplicado;
pub mod valor_hardcoded;
pub mod var_indefinida;
