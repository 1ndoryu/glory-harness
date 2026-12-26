/*! `css-inline-prohibido`: estilos en línea escritos desde código.

[por que] Un `style={{ color: … }}` o un `el.style.color = …` esquiva la hoja de estilos: no
respeta tokens, no se reutiliza, no responde a un tema y su especificidad gana a todo.

[por que `setProperty('--x', v)` se permite] Declarar un token en tiempo de ejecución sí es el
camino: el valor entra al sistema de tokens y el resto del CSS lo consume con `var()`. Es la única
excepción, y solo con nombre literal. La detección vive en el índice para que la excepción sea una
sola definición y no dos.

[por que se mide sobre `con_cadenas`] El estilo en línea vive en un atributo o dentro de una cadena
(`el.style.color = 'red'`); la vista sin cadenas lo borraría. El índice ya lee esa vista. */

use crate::hallazgo::Hallazgo;
use crate::reglas::css::indice::Indice;

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    indice.inline.iter()
        .filter(|i| !indice.suprimida(&i.ruta, "css-inline-prohibido", i.linea))
        .map(|i| Hallazgo::nuevo("css-inline-prohibido", &i.ruta, i.linea,
            "estilo en línea: usa una clase o un token del sistema de diseño"))
        .collect()
}
