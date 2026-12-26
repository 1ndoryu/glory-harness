/*! `permisos-inseguros-shell`: permisos totales (777) sobre archivos o carpetas.

[por que] `chmod 777` o `Permissions::from_mode(0o777)` es el atajo clásico ante un
`Permission denied`: abre el recurso a cualquier usuario (y proceso) del sistema. Los permisos
mínimos (755/750 directorios, 644/600 archivos) con dueño explícito bastan casi siempre.
Es absoluta: ni `sentinela-ok` ni excepciones la callan (SG-122). */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static CHMOD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"chmod\b[^\n]*?(\b0?777\b|a\+rwx|o\+rwx)")
});
static FROM_MODE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"from_mode\(\s*0o0?777\s*\)")
});

pub struct PermisosInsegurosShell;

impl Regla for PermisosInsegurosShell {
    fn nombre(&self) -> &'static str { "permisos-inseguros-shell" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Permisos 777 (chmod o from_mode) sobre archivos o carpetas" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let (Some(chmod), Some(modo)) = (CHMOD.as_ref(), FROM_MODE.as_ref()) else {
            return Vec::new();
        };
        let e = vista.estructura(ruta);
        let mut salida = Vec::new();
        let mut desde = 0usize;
        for (i, linea) in vista.con_cadenas.split('\n').enumerate() {
            let ln = i + 1;
            let ini = desde;
            desde += linea.len() + 1;
            if e.en_test(ln) || apoyo::es_definicion_de_patron(linea) { continue; }
            if !chmod.is_match(linea) && !modo.is_match(linea) { continue; }
            if apoyo::suprimida(ruta, vista, self.nombre(), ln) { continue; }
            let patron = if chmod.is_match(linea) { chmod } else { modo };
            let pos = patron.find(linea).map_or(0, |m| m.start());
            if apoyo::zona(vista, ini + pos) == apoyo::Zona::Comentario { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, ln,
                "permisos 777: usa el mínimo necesario (755/750 directorios, 644/600 archivos) con dueño explícito"));
        }
        salida
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(texto: &str, lengua: crate::lenguaje::Lenguaje) -> usize {
        PermisosInsegurosShell.analizar("a.rs", &Vista::nueva(lengua, texto.to_owned())).len()
    }

    /// chmod 777 (en Rust y en shell) y from_mode(0o777) disparan; 755/644 no.
    #[test]
    fn sg124_permisos_777_disparan_y_los_minimos_no() {
        use crate::lenguaje::Lenguaje as L;
        assert_eq!(cuenta("Command::new(\"chmod\").args([\"-R\", \"777\", dir]);\n", L::Rust), 1);
        assert_eq!(cuenta("chmod -R 777 /srv/datos\n", L::Sh), 1);
        assert_eq!(cuenta("std::fs::set_permissions(p, Permissions::from_mode(0o777));\n", L::Rust), 1);
        assert_eq!(cuenta("chmod 755 script.sh\n", L::Sh), 0);
        assert_eq!(cuenta("Permissions::from_mode(0o644)\n", L::Rust), 0);
    }
}
