/*! `css-clase-huerfana`: una clase definida en CSS que ningún código usa.

[por que el árbol entero] La clase se define en un CSS y se usa en otro archivo (un componente,
una constante que transporta nombres). Con un archivo suelto no se puede decidir.

[por que el tope de 2 caracteres] Una clase de uno o dos caracteres (`a`, `up`) coincide con
palabras de cualquier texto y produciría falsos positivos en serie; por debajo del mínimo no se
reclama (es el mismo `minClassLength: 3` de VarSense).

[por que exige CSS propio] En un proyecto Tailwind las clases se generan en el build y el CSS no
trae selectores: la lista de definidas sería minúscula y todo parecería usado. Si el proyecto no
tiene ninguna regla de clase propia, la regla calla entera.

[por que `setProperty` no cuenta aquí] Un token es una variable, no una clase: el índice de usos
de clase no lo mira y esta regla tampoco debe. */

use crate::hallazgo::Hallazgo;
use crate::reglas::css::indice::Indice;

/// Longitud mínima de una clase para reclamarla; por debajo, cualquier palabra la activa.
pub const MINIMO: usize = 3;

/// ¿El árbol usa la clase? Por su nombre exacto o por el prefijo de una plantilla.
///
/// `toastAccionBtn${variante}` nunca escribe `toastAccionBtnPeligro`; sin el prefijo, cada clase
/// que una plantilla arma salía huérfana.
pub fn usada(indice: &Indice, nombre: &str) -> bool {
    indice.usadas.contains(nombre)
        || indice.prefijos.iter().any(|p| nombre.len() > p.len() && nombre.starts_with(p.as_str()))
}

/// Clases que pone una librería en tiempo de ejecución: `tiptap` (ProseMirror), `cm-editor`
/// (CodeMirror), `monaco-editor`. El CSS las estiliza y ningún archivo las escribe.
const DE_LIBRERIA: &[&str] = &["tiptap", "ProseMirror", "cm-editor", "monaco-editor", "leaflet"];

pub fn de_libreria(nombre: &str) -> bool {
    DE_LIBRERIA.iter().any(|c| nombre == *c || nombre.starts_with(&format!("{c}-")))
}

pub fn hallazgos(indice: &Indice) -> Vec<Hallazgo> {
    // Sin ninguna clase definida no hay hoja propia: un proyecto Tailwind o vacío.
    if indice.clases.is_empty() { return Vec::new(); }
    indice.clases.iter()
        .filter(|c| c.nombre.chars().count() >= MINIMO)
        .filter(|c| !de_libreria(&c.nombre))
        .filter(|c| !usada(indice, &c.nombre))
        .filter(|c| !indice.suprimida(&c.ruta, "css-clase-huerfana", c.linea))
        .map(|c| Hallazgo::nuevo("css-clase-huerfana", &c.ruta, c.linea,
            format!("la clase `{}` no la usa ningún archivo", c.nombre)))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::vista::Vista;

    /// Una clase usada solo en HTML estático no es huérfana; una que no aparece en ningún sitio, sí.
    #[test]
    fn la_clase_usada_en_html_no_es_huerfana() {
        let mut i = Indice::default();
        i.sumar("a.css", &Vista::nueva(crate::lenguaje::Lenguaje::Css,
            ".cabeza { display: flex; }
.sobra { display: none; }
".to_owned()));
        i.sumar_html("index.html", "<div class=\"cabeza fila\">x</div>");
        let hallados: Vec<String> = hallazgos(&i).into_iter().map(|h| h.mensaje).collect();
        assert_eq!(hallados.len(), 1, "{hallados:?}");
        assert!(hallados[0].contains("sobra"), "{hallados:?}");
    }

    /// La clase que una librería pone en runtime no es huérfana; una parecida escrita a mano, sí.
    #[test]
    fn la_clase_de_una_libreria_no_es_huerfana() {
        assert!(de_libreria("tiptap"));
        assert!(de_libreria("cm-editor"));
        assert!(!de_libreria("tiptapear"));
        assert!(!de_libreria("editorial"));
    }

    /// El filtro vive en `hallazgos`, no solo en el ayudante: la clase de librería no se reporta.
    #[test]
    fn la_regla_no_reporta_la_clase_de_la_libreria() {
        let mut i = Indice::default();
        i.sumar("a.css", &Vista::nueva(crate::lenguaje::Lenguaje::Css,
            ".tiptap { outline: none; }\n.propia { color: red; }\n".to_owned()));
        let hallados: Vec<String> = hallazgos(&i).into_iter().map(|h| h.mensaje).collect();
        assert_eq!(hallados.len(), 1, "{hallados:?}");
        assert!(hallados[0].contains("propia"), "{hallados:?}");
    }
}
