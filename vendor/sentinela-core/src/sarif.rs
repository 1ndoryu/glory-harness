/*! SG-219: salida SARIF 2.1.0 de los hallazgos para CI y GitHub code scanning.

[por que] `--json` es el contrato del tablero (lo consume la web del taller); los consumidores de
CI esperan SARIF, el formato que ya exportan `opengrep` y `semgrep`. Un `run` con una regla por
`ruleId` distinta y un resultado por hallazgo alcanza para subirlos como anotaciones sin tocar la
salida por defecto ni el JSON. */

use serde_json::{json, Value};

use crate::hallazgo::Hallazgo;
use crate::reglas;
use crate::sugerencias;

/// Versión del esquema SARIF que se emite.
pub const VERSION: &str = "2.1.0";

/// Documento SARIF 2.1.0 con un `run` de `sentinela`: `tool.driver.rules[]` con id, nombre,
/// descripción y arreglo de cada regla presente (en orden de aparición) y un resultado por
/// hallazgo con regla, nivel (`error`: todo hallazgo bloquea `check`), ruta, línea y mensaje.
pub fn documento(hallazgos: &[Hallazgo], version: &str) -> Value {
    let mut ids: Vec<&str> = Vec::new();
    for h in hallazgos {
        if !ids.contains(&h.regla) { ids.push(h.regla); }
    }
    let catalogo: Vec<Value> = ids.iter().map(|id| json!({
        "id": id,
        "name": id,
        "shortDescription": { "text": descripcion(id) },
        "help": { "text": sugerencias::de(id) },
    })).collect();
    let resultados: Vec<Value> = hallazgos.iter().map(|h| json!({
        "ruleId": h.regla,
        "level": "error",
        "message": { "text": h.mensaje },
        "locations": [{
            "physicalLocation": {
                "artifactLocation": { "uri": h.ruta.replace('\\', "/") },
                "region": { "startLine": h.linea }
            }
        }]
    })).collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": VERSION,
        "runs": [{
            "tool": { "driver": { "name": "sentinela", "version": version, "rules": catalogo } },
            "results": resultados
        }]
    })
}

/// Descripción de la regla: la del catálogo (`TODAS` o `DE_ARBOL`); si no está, una genérica.
fn descripcion(regla: &str) -> &'static str {
    if let Some(r) = reglas::TODAS.iter().find(|r| r.nombre() == regla) { return r.descripcion(); }
    if reglas::DE_ARBOL.contains(&regla) { return reglas::descripcion_de_arbol(regla); }
    "Regla de sentinela"
}

#[cfg(test)]
mod pruebas {
    use super::{documento, VERSION};
    use crate::hallazgo::Hallazgo;

    fn hallazgo(regla: &'static str, ruta: &str, linea: usize, mensaje: &str) -> Hallazgo {
        Hallazgo::nuevo(regla, ruta, linea, mensaje)
    }

    #[test]
    fn sg219_documento_sarif_con_reglas_unicas_y_resultados() {
        let hallazgos = vec![
            hallazgo("any-explicito", "src/a.ts", 3, "m1"),
            hallazgo("any-explicito", "src/a.ts", 9, "m2"),
            hallazgo("codigo-incompleto", "src/b.rs", 1, "m3"),
        ];
        let doc = documento(&hallazgos, "1.0.0");
        assert_eq!(doc["version"], VERSION);
        assert_eq!(doc["$schema"], "https://json.schemastore.org/sarif-2.1.0.json");
        let run = &doc["runs"][0];
        assert_eq!(run["tool"]["driver"]["name"], "sentinela");
        assert_eq!(run["tool"]["driver"]["version"], "1.0.0");
        assert_eq!(run["tool"]["driver"]["rules"].as_array().map(Vec::len), Some(2), "una regla por ruleId distinto");
        assert_eq!(run["tool"]["driver"]["rules"][0]["id"], "any-explicito");
        assert_eq!(run["tool"]["driver"]["rules"][0]["name"], "any-explicito");
        assert_eq!(run["tool"]["driver"]["rules"][1]["id"], "codigo-incompleto");
        assert_eq!(run["results"].as_array().map(Vec::len), Some(3));
        assert_eq!(run["results"][0]["ruleId"], "any-explicito");
        assert_eq!(run["results"][0]["level"], "error");
        assert_eq!(run["results"][0]["message"]["text"], "m1");
        assert_eq!(run["results"][0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"], "src/a.ts");
        assert_eq!(run["results"][0]["locations"][0]["physicalLocation"]["region"]["startLine"], 3);
        assert_eq!(run["results"][2]["locations"][0]["physicalLocation"]["region"]["startLine"], 1);
    }

    #[test]
    fn sg219_arbol_limpio_sin_resultados_ni_reglas() {
        let doc = documento(&[], "1.0.0");
        assert_eq!(doc["runs"][0]["results"].as_array().map(Vec::len), Some(0));
        assert_eq!(doc["runs"][0]["tool"]["driver"]["rules"].as_array().map(Vec::len), Some(0));
    }
}
