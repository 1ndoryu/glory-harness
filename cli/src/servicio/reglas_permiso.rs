//! [V98] Reglas de permiso persistentes (`24CA-1` C2): "Permitir siempre"
//! guarda en la tabla `config` (clave `permisos.reglas`) la misma regla
//! `Allow` que el registro crea para la clase derivada, y se reaplica al
//! construir o reconstruir el runtime: así sobrevive a cambios de
//! modelo/workspace y a reinicios. "Esta sesión" solo vive en el registro
//! del runtime en curso.

use glory_harness_core::regla::ReglaPermiso;
use glory_harness_core::runtime::AgentRuntime;

use crate::PersistenciaSqlite;

/// Clave de `config` donde se guarda la lista JSON de reglas.
pub(crate) const CLAVE_REGLAS: &str = "permisos.reglas";

/// Reglas persistidas (JSON inválido o ausente → lista vacía, fail-closed:
/// no se abre ningún permiso por un valor corrupto).
pub(crate) fn leer_reglas(persistencia: &PersistenciaSqlite) -> Vec<ReglaPermiso> {
    persistencia
        .config_leer(CLAVE_REGLAS)
        .ok()
        .flatten()
        .and_then(|texto| serde_json::from_str::<Vec<ReglaPermiso>>(&texto).ok())
        .unwrap_or_default()
}

/// Añade una regla (si no estaba ya) y la guarda.
pub(crate) fn guardar_regla(
    persistencia: &PersistenciaSqlite,
    regla: ReglaPermiso,
) -> Result<(), String> {
    let mut reglas = leer_reglas(persistencia);
    if reglas.iter().any(|r| r == &regla) {
        return Ok(());
    }
    reglas.push(regla);
    let texto = serde_json::to_string(&reglas).map_err(|e| e.to_string())?;
    persistencia
        .config_guardar(CLAVE_REGLAS, &texto)
        .map_err(|e| e.to_string())
}

/// [V101] Quita la regla guardada con esa categoría y patrón exactos;
/// devuelve si existía. El runtime vigente la conserva hasta reconstruirse:
/// el llamador que quiera efecto inmediato reconfigura después.
pub(crate) fn quitar_regla(
    persistencia: &PersistenciaSqlite,
    categoria: &str,
    patron: &str,
) -> Result<bool, String> {
    let mut reglas = leer_reglas(persistencia);
    let antes = reglas.len();
    reglas.retain(|r| !(r.categoria == categoria && r.patron == patron));
    if reglas.len() == antes {
        return Ok(false);
    }
    let texto = serde_json::to_string(&reglas).map_err(|e| e.to_string())?;
    persistencia
        .config_guardar(CLAVE_REGLAS, &texto)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

/// Reaplica al registro del runtime las reglas guardadas por el usuario.
pub(crate) fn aplicar_reglas_persistidas(
    persistencia: &PersistenciaSqlite,
    runtime: &AgentRuntime,
) {
    for regla in leer_reglas(persistencia) {
        runtime.registry.establecer_regla(regla);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glory_harness_core::permiso::Permiso;

    #[test]
    fn guardar_y_leer_reglas_es_idempotente() {
        let p = PersistenciaSqlite::en_memoria().expect("BD en memoria");
        let regla = ReglaPermiso::nueva("comando:alto", "**", Permiso::Allow);
        guardar_regla(&p, regla.clone()).expect("guardar");
        guardar_regla(&p, regla.clone()).expect("guardar repetida");
        let leidas = leer_reglas(&p);
        assert_eq!(leidas.len(), 1);
        assert_eq!(leidas[0], regla);
    }

    #[test]
    fn quitar_regla_elimina_solo_la_coincidente() {
        let p = PersistenciaSqlite::en_memoria().expect("BD en memoria");
        let una = ReglaPermiso::nueva("comando:seguro", "**", Permiso::Allow);
        let otra = ReglaPermiso::nueva("archivo:lectura", "docs/**", Permiso::Allow);
        guardar_regla(&p, una.clone()).expect("guardar");
        guardar_regla(&p, otra.clone()).expect("guardar");
        assert!(quitar_regla(&p, "comando:seguro", "**").expect("quitar"));
        assert!(!quitar_regla(&p, "comando:seguro", "**").expect("repetida"));
        let leidas = leer_reglas(&p);
        assert_eq!(leidas, vec![otra]);
    }

    #[test]
    fn reglas_corruptas_no_abren_permisos() {
        let p = PersistenciaSqlite::en_memoria().expect("BD en memoria");
        p.config_guardar(CLAVE_REGLAS, "{no-json").expect("guardar basura");
        assert!(leer_reglas(&p).is_empty());
    }
}
