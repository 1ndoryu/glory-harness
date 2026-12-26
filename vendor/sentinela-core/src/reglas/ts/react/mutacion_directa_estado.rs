/*! `mutacion-directa-estado`: escribir en el estado en vez de reemplazarlo.

[por que] React y Zustand comparan por referencia: `estado.push(x)` cambia el contenido sin cambiar
la referencia, así que la vista no se entera y el bug es invisible (el dato está, la pantalla no).
La mutación se reconoce porque el receptor es el segundo elemento de un `useState` o el valor de un
selector del store.

[por que exige el receptor declarado] `lista.push` sobre una variable local es normal; solo es
deuda cuando el receptor es estado. Se comprueba el nombre contra las declaraciones del archivo. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Mutadores de array/objeto in situ.
static MUTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(push|pop|shift|unshift|splice|sort|reverse|fill)\s*\(")
});

/// Nombre del estado en una línea de `useState`: el primer elemento de `const [x, setX] = …`.
fn nombre_de_use_state(linea: &str) -> Option<String> {
    let antes = linea.get(..linea.find("useState")?)?;
    let trozo = antes.get(antes.rfind('[')? + 1..antes.rfind(']')?)?;
    let nombre = trozo.split(',').next()?;
    let limpio = nombre.trim().trim_start_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '$');
    (!limpio.is_empty()).then(|| limpio.to_owned())
}

/// Nombre del estado en un selector de store: `const items = useStore(s => s.items)`.
fn nombre_de_selector(linea: &str) -> Option<String> {
    let trozo = linea.get(..linea.find("= use")?)?;
    let nombre = trozo.trim().trim_start_matches("const ").trim();
    (!nombre.is_empty() && !nombre.contains(' ')).then(|| nombre.to_owned())
}

/// Nombres de estado del archivo: el valor de `useState` y los selectores de un store.
///
/// [por que se quitan los reutilizados] Un archivo puede tener `const [lineas, setLineas]` en un
/// componente y un `const lineas = []` local en otro sitio: el mismo nombre, distinto alcance. Si
/// el nombre también se declara sin estado, no se puede decidir y no se reclama.
fn nombres_estado(vista: &Vista) -> Vec<String> {
    let mut nombres: Vec<String> = Vec::new();
    let mut locales: Vec<String> = Vec::new();
    for linea in apoyo::lineas_codigo(vista) {
        for nombre in [nombre_de_use_state(linea), nombre_de_selector(linea)].into_iter().flatten() {
            if !nombres.contains(&nombre) { nombres.push(nombre); }
        }
        if linea.contains("useState") || linea.contains("= use") { continue; }
        let t = linea.trim_start();
        let resto = t.strip_prefix("const ").or_else(|| t.strip_prefix("let ")).or_else(|| t.strip_prefix("var "));
        if let Some(resto) = resto {
            let nombre = resto.split(['=', ':']).next().unwrap_or("").trim();
            if !nombre.is_empty() && !nombre.contains(' ') { locales.push(nombre.to_owned()); }
        }
    }
    nombres.retain(|n| !locales.contains(n));
    nombres
}

pub struct MutacionDirectaEstado;

impl Regla for MutacionDirectaEstado {
    fn nombre(&self) -> &'static str { "mutacion-directa-estado" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Mutación in situ de un valor de estado" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let Some(muta) = MUTA.as_ref() else { return Vec::new() };
        let estado = nombres_estado(vista);
        if estado.is_empty() { return Vec::new(); }
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                if e.en_test(ln) || apoyo::es_definicion_de_patron(l) || !muta.is_match(l) { return false; }
                if apoyo::suprimida(ruta, vista, self.nombre(), ln) { return false; }
                // El receptor del mutador debe ser un nombre de estado.
                estado.iter().any(|n| {
                    Regex::new(&format!(r"\b{}\s*\.\s*(push|pop|shift|unshift|splice|sort|reverse|fill)\s*\(", regex::escape(n)))
                        .is_ok_and(|re| re.is_match(l))
                })
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "mutación in situ del estado: React no ve el cambio; crea un valor nuevo"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str) -> usize {
        MutacionDirectaEstado.analizar("a.tsx", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// El estado mutado dispara; un array local con el mismo nombre no.
    #[test]
    fn el_estado_mutado_dispara_y_el_local_con_el_mismo_nombre_calla() {
        let estado = "const [items, setItems] = useState<Item[]>([]);\nfunction f() {\n  items.push(x);\n}\n";
        assert_eq!(cuenta(estado), 1);
        let local = "const [items, setItems] = useState<Item[]>([]);\nfunction g() {\n  const items: Item[] = [];\n  items.push(x);\n}\n";
        assert_eq!(cuenta(local), 0, "el `items` local no es el estado");
    }
}
