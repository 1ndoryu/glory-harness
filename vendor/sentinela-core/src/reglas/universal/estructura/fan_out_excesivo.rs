/*! `fan-out-excesivo`: un archivo que importa medio proyecto.

[por que 15] Es el mismo tope que el plan: por debajo, un módulo con muchas dependencias sigue
siendo legible; por encima, es un «módulo dios» que cambia con todo y se prueba con nada.

[por que solo internos] Importar 30 paquetes de npm no dice nada del diseño; importar 20 módulos
del propio proyecto sí. */

use std::collections::BTreeSet;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::vista::Vista;

/// Módulos internos distintos a partir de los cuales se avisa.
pub const TOPE: usize = 15;

pub struct FanOutExcesivo;

impl Regla for FanOutExcesivo {
    fn nombre(&self) -> &'static str { "fan-out-excesivo" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Archivo que importa más de 15 módulos internos distintos" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let modulos = internos(&vista.original, vista);
        if modulos.len() <= TOPE { return Vec::new(); }
        vec![Hallazgo::nuevo(self.nombre(), ruta, 1,
            format!("importa {} módulos internos distintos (tope {}); divide por responsabilidad",
                modulos.len(), TOPE))]
    }
}

/// Módulos internos distintos: rutas relativas de TS/JS y `crate::`/`super::` de Rust.
fn internos(texto: &str, vista: &Vista) -> BTreeSet<String> {
    let _ = vista;
    let mut salida = BTreeSet::new();
    for linea in texto.split('\n') {
        salida.extend(especificadores_ts(linea));
        salida.extend(especificadores_rust(linea));
    }
    salida
}

fn especificadores_ts(linea: &str) -> Vec<String> {
    let Some(r) = regex_ts() else { return Vec::new() };
    r.captures_iter(linea).filter_map(|c| c.get(1)).map(|m| m.as_str().to_owned())
        .filter(|s| s.starts_with('.')).collect()
}

fn especificadores_rust(linea: &str) -> Vec<String> {
    let Some(r) = regex_rust() else { return Vec::new() };
    r.captures_iter(linea).filter_map(|c| c.get(1)).map(|m| m.as_str().to_owned())
        .filter(|s| s.starts_with("crate::") || s.starts_with("super::")).collect()
}

fn regex_ts() -> Option<&'static Regex> {
    use std::sync::LazyLock;
    static R: LazyLock<Option<Regex>> = LazyLock::new(|| {
        crate::reglas::apoyo::compilar(r#"(?:from|import)\s*\(?\s*["']([^"']+)["']"#)
    });
    R.as_ref()
}

fn regex_rust() -> Option<&'static Regex> {
    use std::sync::LazyLock;
    static R: LazyLock<Option<Regex>> = LazyLock::new(|| {
        crate::reglas::apoyo::compilar(r"^\s*use\s+((?:crate|super)::[A-Za-z0-9_:]+)")
    });
    R.as_ref()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dispara(texto: &str) -> bool {
        !FanOutExcesivo.analizar("a.ts", &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).is_empty()
    }

    #[test]
    fn dieciseis_internos_disparan_y_quince_no() {
        let imports: String = (0..16).map(|i| format!("import {{ a{i} }} from \"./m{i}\";\n")).collect();
        assert!(dispara(&imports));
        let quince: String = (0..15).map(|i| format!("import {{ a{i} }} from \"./m{i}\";\n")).collect();
        assert!(!dispara(&quince));
    }

    #[test]
    fn los_paquetes_externos_no_cuentan() {
        let texto: String = (0..20).map(|i| format!("import x{i} from \"paquete{i}\";\n")).collect();
        assert!(!dispara(&texto));
    }
}
