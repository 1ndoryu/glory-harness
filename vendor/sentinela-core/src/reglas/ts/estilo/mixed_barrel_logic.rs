/*! `mixed-barrel-logic`: un `index.ts` que dejó de ser un índice.

[por que] Un barrel (`index.ts`) existe para reexportar: importarlo arrastra el módulo entero. Si
además define lógica (funciones, constantes, efectos), todo el que importa un solo símbolo se lleva
el resto, y un ciclo de importación pasa de imposible a habitual.

Se mira solo el archivo cuyo nombre es `index.*`; el resto de archivos no son barrels. Se exime una
constante de reexportación trivial (`export const x = reexport`). */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Definición real: función, clase, efecto o constante con inicializador.
static LOGICA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"^\s*(export\s+)?(async\s+)?(function|class)\s+\w+|^\s*(export\s+)?(const|let)\s+\w+\s*=")
});

fn es_barrel(ruta: &str) -> bool {
    let archivo = ruta.replace('\\', "/").rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    archivo.starts_with("index.") && (archivo.ends_with(".ts") || archivo.ends_with(".tsx") || archivo.ends_with(".js"))
}

/// ¿El archivo es el arranque del programa y no un índice de importaciones?
///
/// [por que] `src/server/index.ts` se ejecuta (`listen(...)`), no se importa como barrel: nadie
/// arrastra el servidor por pedir un símbolo. Reclamarlo era un falso positivo con nombre de regla.
fn es_entrada(vista: &Vista) -> bool {
    vista.codigo.lines().any(|l| {
        let t = l.trim_start();
        t.starts_with("#!") || t.contains(".listen(") || t.contains("createServer(")
    })
}

pub struct MixedBarrelLogic;

impl Regla for MixedBarrelLogic {
    fn nombre(&self) -> &'static str { "mixed-barrel-logic" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Barrel `index` con lógica además de reexportaciones" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if !es_barrel(ruta) || es_entrada(vista) { return Vec::new(); }
        let Some(logica) = LOGICA.as_ref() else { return Vec::new() };
        let e = vista.estructura(ruta);
        apoyo::lineas_codigo(vista).iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                !e.en_test(ln) && logica.is_match(l)
                    && !l.contains("export *") && !l.contains("export {")
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "el barrel define lógica; muévela a su módulo y deja solo reexportaciones"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(ruta: &str, texto: &str) -> usize {
        MixedBarrelLogic.analizar(ruta, &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Un `index.ts` que solo reexporta no es un barrel con lógica.
    #[test]
    fn el_indice_que_solo_reexporta_calla() {
        assert_eq!(cuenta("src/x/index.ts", "export * from './a';\nexport { b } from './b';\n"), 0);
        assert_eq!(cuenta("src/x/index.ts", "export const puerto = 1;\n"), 1);
    }

    /// El arranque del programa no es un barrel aunque se llame `index.ts`.
    #[test]
    fn el_arranque_del_servidor_no_es_un_barrel() {
        assert_eq!(cuenta("src/server/index.ts",
            "export const PUERTO = 3000;\nconst s = createServer(app);\ns.listen(PUERTO);\n"), 0);
    }
}
