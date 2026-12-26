/*! `api-endpoint-faltante`: una llamada a una ruta que el contrato ya no declara.

[por que solo con `openapi.json`] Sin contrato no hay verdad contra la que comparar, y adivinar
rutas produce falsos positivos en serie. La regla solo corre cuando la raíz tiene un `openapi.json`.

[por que es regla de árbol y no de archivo] Necesita la raíz para leer el contrato, y `Regla`
solo recibe `(ruta, vista)`. La resuelve el motor una vez por pasada, como `higiene-cargo`.

Con `openapi.yaml` calla: leer YAML pediría otra dependencia, y un contrato que no se puede leer
no debe generar hallazgos inventados. */

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::reglas::apoyo;

/// Ruta escrita en una llamada HTTP: `api.get('/x')`, `fetch(`${BASE}/x`)`, `http.post("/x")`.
static RUTA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"(?i)\b(api|http|cliente|client|axios)\.(get|post|put|patch|delete)\s*\(\s*[`'"]([^`'"]+)"#)
});

/// Normaliza una ruta para comparar: quita query, parámetros con nombre y la barra final.
fn normalizar(ruta: &str) -> String {
    let sin_query = ruta.split(['?', '#']).next().unwrap_or("");
    let mut salida = String::with_capacity(sin_query.len());
    let mut en_param = false;
    for c in sin_query.chars() {
        match c {
            '{' | ':' => {
                if !en_param { salida.push_str("{}"); }
                en_param = true;
            }
            '}' => en_param = false,
            '/' if en_param => { en_param = false; salida.push('/'); }
            _ if en_param => {}
            _ => salida.push(c),
        }
    }
    salida.trim_end_matches('/').to_owned()
}

/// Hallazgos de toda la pasada: lee el contrato de `raiz` y luego cada archivo fuente de `rutas`.
pub fn hallazgos(raiz: &Path, rutas: &[String]) -> Vec<Hallazgo> {
    let Some(declaradas) = contrato(raiz) else { return Vec::new() };
    let Some(patron) = RUTA.as_ref() else { return Vec::new() };
    let mut salida = Vec::new();
    // [por que canonicalizar] `rutas` viene de la CLI o de la entrada estándar: un `..` no debe
    // poder sacar la lectura del árbol analizado.
    let Ok(base) = raiz.canonicalize() else { return Vec::new() };
    for ruta in rutas {
        let Ok(absoluta) = base.join(ruta).canonicalize() else { continue };
        if !absoluta.starts_with(&base) { continue; }
        let Ok(texto) = std::fs::read_to_string(&absoluta) else { continue };
        for (i, linea) in texto.split('\n').enumerate() {
            let ln = i + 1;
            if apoyo::es_definicion_de_patron(linea) { continue; }
            let Some(c) = patron.captures(linea) else { continue };
            let Some(escrita) = c.get(3).map(|m| m.as_str()) else { continue };
            // Una ruta armada con plantilla se compara por su prefijo literal: `/${id}` corta ahí.
            let literal = escrita.split("${").next().unwrap_or(escrita);
            let pedida = normalizar(literal.rsplit("//").next().unwrap_or(literal));
            let Some(pedida) = pedida.find('/').and_then(|p| pedida.get(p..)) else { continue };
            if declaradas.iter().any(|d| d == pedida) { continue; }
            // Prefijo de plantilla: se acepta si el contrato tiene una ruta que lo continúa.
            let por_prefijo = pedida.len() > 1
                && declaradas.iter().any(|d| pedida.starts_with(d.as_str()) || d.starts_with(pedida));
            if por_prefijo { continue; }
            salida.push(Hallazgo::nuevo("api-endpoint-faltante", ruta, ln,
                format!("`{pedida}` no está en openapi.json")));
        }
    }
    salida
}

/// Rutas del `openapi.json` de la raíz, normalizadas; `None` si no hay contrato legible.
fn contrato(raiz: &Path) -> Option<Vec<String>> {
    let texto = std::fs::read_to_string(raiz.join("openapi.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&texto).ok()?;
    let rutas = json.get("paths")?.as_object()?;
    Some(rutas.keys().map(|k| normalizar(k)).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn normaliza_parametros_y_barras() {
        assert_eq!(normalizar("/api/x/{id}/"), "/api/x/{}");
        assert_eq!(normalizar("/api/x?q=1"), "/api/x");
    }

    #[test]
    fn marca_la_ruta_ausente_y_deja_pasar_la_declarada() {
        // Directorio propio de la prueba: dentro de `target`, que el barrido del taller ya ignora.
        let base = std::env::temp_dir().join(format!("sentinela-api-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        assert!(std::fs::create_dir_all(&base).is_ok(), "crear directorio de prueba");
        assert!(std::fs::write(base.join("openapi.json"), r#"{"paths":{"/api/ok":{},"/api/x/{id}":{}}}"#).is_ok());
        assert!(std::fs::write(
            base.join("cliente.ts"),
            "api.get('/api/ok');\napi.post('/api/fantasma');\napi.get(`/api/x/${id}`);\n",
        ).is_ok());
        let encontrados = hallazgos(&base, &["cliente.ts".to_owned()]);
        assert_eq!(encontrados.len(), 1, "{encontrados:?}");
        assert!(encontrados[0].mensaje.contains("fantasma"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
