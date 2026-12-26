/*! Reglas de TypeScript/React: deuda mecánica, no diseño de un producto concreto.

[por que ninguna regla de botones/modales/tarjetas] El plan lo prohíbe: una regla de diseño de un
proyecto concreto obliga a excepciones en los demás y envejece con el primer rediseño.

[por que tres subcarpetas] `directorio-abarrotado` marca más de 12 archivos fuente en un
directorio, y una regla no debe eximir a la carpeta de la que ella misma vive. Repartirlas por
tema (React, red, estilo) las deja en tamaños que el propio gate acepta. */

pub mod estilo;
pub mod react;
pub mod red;
