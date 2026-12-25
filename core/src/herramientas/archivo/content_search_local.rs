//! Recorrido local acotado de emergencia (índice no disponible): misma
//! confirmación por regex y misma lectura vía `sandbox.leer`.

use super::*;

struct Estado<'a> {
    sandbox: &'a SandboxArchivos,
    base: &'a Path,
    expresion: &'a regex::Regex,
    glob: Option<&'a str>,
    ficheros: usize,
    halladas: Vec<Coincidencia>,
}

fn pasa_glob(glob: Option<&str>, rel_s: &str) -> bool {
    let Some(g) = glob else {
        return true;
    };
    let nombre = rel_s.rsplit('/').next().unwrap_or(rel_s);
    nombre == g || glob_simple(g, nombre)
}

fn visitar(estado: &mut Estado<'_>, dir: &Path, profundidad: usize) {
    if profundidad > LOCAL_MAX_PROFUNDIDAD || estado.ficheros >= LOCAL_MAX_FICHEROS {
        return;
    }
    let Ok(entradas) = std::fs::read_dir(dir) else {
        return;
    };
    for entrada in entradas.flatten() {
        if estado.ficheros >= LOCAL_MAX_FICHEROS {
            return;
        }
        let ruta = entrada.path();
        if ruta.is_dir() {
            visitar(estado, &ruta, profundidad + 1);
        } else if ruta.is_file() {
            let Ok(rel) = ruta.strip_prefix(estado.base) else {
                continue;
            };
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            if !pasa_glob(estado.glob, &rel_s) {
                continue;
            }
            if entrada
                .metadata()
                .is_ok_and(|m| m.len() > CONTENT_MAX_BYTES_FICHERO)
            {
                continue;
            }
            estado.ficheros += 1;
            let Ok((contenido, _)) = estado
                .sandbox
                .leer(&rel_s, CONTENT_MAX_BYTES_FICHERO as usize)
            else {
                continue;
            };
            if contenido.contains('\0') {
                continue;
            }
            acumular_coincidencias(estado.expresion, &rel_s, &contenido, &mut estado.halladas);
        }
    }
}

pub(super) fn recorrido_local(
    sandbox: &SandboxArchivos,
    base: &Path,
    expresion: &regex::Regex,
    glob: Option<&str>,
) -> Vec<Coincidencia> {
    let mut estado = Estado {
        sandbox,
        base,
        expresion,
        glob,
        ficheros: 0,
        halladas: Vec::new(),
    };
    visitar(&mut estado, base, 0);
    estado.halladas
}
