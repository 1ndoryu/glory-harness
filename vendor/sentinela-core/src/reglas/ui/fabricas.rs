/*! `ui-primitiva-cruda` en `.ts` vanilla: controles creados con fábricas DOM.

[por que existe] El índice UI solo miraba `.tsx/.jsx` (la señal cruda era JSX). En proyectos
donde los controles nacen de `createEl('input', …)` o `document.createElement('button')` dentro
de un `.ts`, un `<input>` crudo pasaba el gate sin aviso (WANDORI-OS, SG-222): salió un control
sin el componente propio `createInput`. Aquí se leen esas fábricas con el mismo contrato
(`UsoCrudo`) que el índice JSX para que `ui-primitiva-cruda` las juzgue igual.

[por que sin dueños] Un `.ts` de fábricas no se declara dueño de la primitiva: el dueño sigue
siendo el componente JSX que la envuelve. El `.ts` dentro de `componentes/`/`ui/` queda exento
como interno (`en_componentes`), igual que un compuesto `.tsx`. */

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::reglas::apoyo;
use crate::vista::Vista;

use super::indice::{self, ArchivoUi, Primitiva, UsoCrudo};

/// Fábricas DOM vigiladas: `createEl('input', …)` y `createElement('button')`, con genérico opcional.
static FABRICA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(
        r#"(?:^|[^\w$])(createEl|createElement)\s*(?:<[^<>\n]{0,80}>)?\s*\(\s*["'](input|button|select|textarea)["']"#,
    )
});

/// Hechos UI de un `.ts` vanilla (solo fábricas); `None` si no es `.ts`, es `.d.ts` o es de prueba.
pub fn hechos(ruta: &str, vista: &Vista) -> Option<ArchivoUi> {
    if !super::es_ts_vanilla(ruta) || indice::es_de_prueba(ruta) { return None; }
    let texto = &vista.con_cadenas;
    let mut crudos = crudos(texto, vista);
    crudos.sort_by(|a, b| (a.linea, a.primitiva, &a.senal).cmp(&(b.linea, b.primitiva, &b.senal)));
    crudos.dedup_by(|a, b| a.primitiva == b.primitiva && a.linea == b.linea && a.senal == b.senal);
    Some(ArchivoUi {
        ruta: ruta.to_owned(),
        exporta: indice::nombre_exportado(texto).unwrap_or_else(|| indice::nombre_de_archivo(ruta)),
        en_componentes: indice::en_componentes(ruta),
        crudos,
        dueno_lineas: BTreeMap::new(),
        fuertes: BTreeMap::new(),
        raiz_lineas: BTreeMap::new(),
        etiquetas: BTreeSet::new(),
    })
}

/// Usos crudos de las fábricas DOM del texto (los comentarios ya vienen en blanco en la vista).
fn crudos(texto: &str, vista: &Vista) -> Vec<UsoCrudo> {
    let Some(re) = FABRICA.as_ref() else { return Vec::new() };
    let mut salida = Vec::new();
    for c in re.captures_iter(texto) {
        let (Some(fabrica), Some(etiqueta)) = (c.get(1), c.get(2)) else { continue };
        let primitiva = match etiqueta.as_str() {
            "input" => Primitiva::Entrada,
            "button" => Primitiva::Boton,
            "select" => Primitiva::Selector,
            _ => Primitiva::AreaTexto,
        };
        salida.push(UsoCrudo {
            primitiva,
            // La línea sale de la fábrica, no del carácter previo que la regex consume para el límite.
            linea: vista.linea_de(fabrica.start()),
            senal: format!("{}('{}')", fabrica.as_str(), etiqueta.as_str()),
        });
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    // Sin expect/unwrap (lint del workspace): si no extrae, el doble vacío hace fallar el assert.
    fn extrae(ruta: &str, fuente: &str) -> ArchivoUi {
        match hechos(ruta, &Vista::nueva(Lenguaje::Ts, fuente.to_owned())) {
            Some(a) => a,
            None => ArchivoUi {
                ruta: ruta.to_owned(), exporta: String::new(), en_componentes: false, crudos: Vec::new(),
                dueno_lineas: BTreeMap::new(), fuertes: BTreeMap::new(), raiz_lineas: BTreeMap::new(),
                etiquetas: BTreeSet::new(),
            },
        }
    }

    /// `createEl('input', …)` y `document.createElement('button')` en un `.ts` son crudos con línea.
    #[test]
    fn las_fabricas_dom_en_ts_son_crudos() {
        let a = extrae("interfaz/src/features/settings/social-links.ts",
            "const campo = createEl('input', { type: 'url' });\ndocument.createElement(\"button\");\nconst s = createEl<HTMLSelectElement>('select', {});\n");
        let pares: Vec<(Primitiva, usize, &str)> = a.crudos.iter()
            .map(|u| (u.primitiva, u.linea, u.senal.as_str())).collect();
        assert_eq!(pares, vec![
            (Primitiva::Entrada, 1, "createEl('input')"),
            (Primitiva::Boton, 2, "createElement('button')"),
            (Primitiva::Selector, 3, "createEl('select')"),
        ], "{pares:?}");
    }

    /// Comentarios, `.test.ts`, `.d.ts` y `.tsx` quedan fuera de las fábricas; `recreateEl` tampoco.
    #[test]
    fn comentarios_pruebas_y_otros_sufijos_quedan_fuera() {
        let comentado = extrae("src/app.ts", "// createEl('input')\n/* createElement('button') */\nconst x = recreateEl('input');\n");
        assert!(comentado.crudos.is_empty(), "{:?}", comentado.crudos);
        let v = Vista::nueva(Lenguaje::Ts, "const a = createEl('input');\n".into());
        assert!(hechos("src/app.test.ts", &v).is_none());
        assert!(hechos("src/tipos.d.ts", &v).is_none());
        assert!(hechos("src/Pantalla.tsx", &v).is_none());
    }

    /// El `.ts` dentro de una carpeta de componentes queda marcado como interno (exento en la regla).
    #[test]
    fn en_componentes_marca_interno() {
        let a = extrae("interfaz/src/components/ui/input.ts", "export function createInput() { return createEl('input', {}); }\n");
        assert!(a.en_componentes, "{a:?}");
        assert_eq!(a.exporta, "createInput");
        assert_eq!(a.crudos.len(), 1);
    }
}
