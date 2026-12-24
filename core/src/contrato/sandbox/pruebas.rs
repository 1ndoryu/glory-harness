// Pruebas movidas del modulo padre (archivo-enorme): usan `use super::*`.

use super::SandboxArchivos;
use std::fs;

fn sandbox_tmp(nombre: &str) -> SandboxArchivos {
    let dir =
        std::env::temp_dir().join(format!("agente-sandbox-{nombre}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("crear tmp");
    SandboxArchivos::nuevo(&dir).expect("sandbox")
}

#[test]
fn rechaza_escapar_con_dotdot() {
    let sb = sandbox_tmp("dotdot");
    let err = sb.resolver("../fuera.txt").unwrap_err();
    assert!(err.to_string().contains("'..'"));
}

#[test]
fn rechaza_rutas_absolutas() {
    let sb = sandbox_tmp("abs");
    assert!(sb.resolver("C:\\Windows\\system32\\config").is_err());
}

/* ===== [139A-8 F5n/K8] Traversal TOCTOU: enlaces, rename, swap ===== */

/// Crea un symlink al archivo `origen` en `enlace`. En Windows exige
/// modo desarrollador/admin: el llamador omite el test si falla.
#[cfg(unix)]
fn enlazar(origen: &std::path::Path, enlace: &std::path::Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(origen, enlace)
}

#[cfg(windows)]
fn enlazar(origen: &std::path::Path, enlace: &std::path::Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(origen, enlace)
}

#[test]
fn deniega_enlace_final_a_destino_externo() {
    let sb = sandbox_tmp("enlace");
    let fuera = std::env::temp_dir().join(format!(
        "agente-sandbox-fuera-{}.txt",
        std::process::id()
    ));
    fs::write(&fuera, "externo").expect("semilla externa");
    let enlace = sb.raiz.join("atajo.txt");
    if enlazar(&fuera, &enlace).is_err() {
        eprintln!("sin privilegio para symlinks: test omitido");
        let _ = fs::remove_file(&fuera);
        return;
    }
    let err = sb.resolver("atajo.txt").unwrap_err();
    assert!(err.to_string().contains("enlace"), "inesperado: {err}");
    let err = sb.leer("atajo.txt", 1024).unwrap_err();
    assert!(err.to_string().contains("enlace"), "inesperado: {err}");
    let _ = fs::remove_file(&enlace);
    let _ = fs::remove_file(&fuera);
}

#[test]
fn rename_tras_resolver_falla_cerrado() {
    let sb = sandbox_tmp("rename");
    sb.escribir("nota.txt", "hola").expect("escribir");
    let canonica = sb.resolver("nota.txt").expect("resolver");
    /* El archivo se mueve entre la validación y la lectura: fail-closed
     * (determinista; el rename concurrente real lo cubre la
     * revalidación post-E/S con el mismo código). */
    fs::rename(&canonica, sb.raiz.join("movida.txt")).expect("rename");
    assert!(sb.leer("nota.txt", 1024).is_err());
    let err = super::revalidar_contencion(sb.raiz(), &canonica).unwrap_err();
    assert!(err.to_string().contains("desapareció"), "inesperado: {err}");
}

#[test]
fn revalidacion_detecta_swap_a_fuera() {
    let sb = sandbox_tmp("swap");
    sb.escribir("dato.txt", "dentro").expect("escribir");
    let canonica = sb.resolver("dato.txt").expect("resolver");
    assert!(super::revalidar_contencion(sb.raiz(), &canonica).is_ok());
    /* Swap: el path pasa a ser un enlace a un archivo externo; la ruta
     * canónica ya no coincide con la validada. */
    let fuera = std::env::temp_dir().join(format!(
        "agente-sandbox-swap-{}.txt",
        std::process::id()
    ));
    fs::write(&fuera, "externo").expect("semilla externa");
    fs::remove_file(&canonica).expect("quitar original");
    if enlazar(&fuera, &canonica).is_err() {
        eprintln!("sin privilegio para symlinks: swap omitido");
        let _ = fs::remove_file(&fuera);
        return;
    }
    let err = super::revalidar_contencion(sb.raiz(), &canonica).unwrap_err();
    assert!(err.to_string().contains("cambió"), "inesperado: {err}");
    let _ = fs::remove_file(&canonica);
    let _ = fs::remove_file(&fuera);
}

#[test]
fn bloquea_secretos_antes_de_leer() {
    let sb = sandbox_tmp("secrets");
    let ruta = sb.raiz.join(".env");
    fs::write(&ruta, "SECRETO=1").expect("escribir .env");
    assert!(sb.es_secreto(".env"));
    let err = sb.leer(".env", 1024).unwrap_err();
    assert!(err.to_string().contains("lista negra"));
    assert!(sb.es_secreto("carpeta/id_rsa"));
    assert!(sb.es_secreto("credenciales.pem"));
    assert!(sb.es_secreto(".git/config"));
    assert!(!sb.es_secreto("notas.txt"));
}

#[test]
fn lee_y_escribe_dentro_del_workspace() {
    let sb = sandbox_tmp("rw");
    let escrita = sb.escribir("sub/dir/nota.txt", "hola").expect("escribir");
    assert!(escrita.exists());
    let (contenido, truncado) = sb.leer("sub/dir/nota.txt", 1024).expect("leer");
    assert_eq!(contenido, "hola");
    assert!(!truncado);
}

#[test]
fn trunca_con_aviso() {
    let sb = sandbox_tmp("trunc");
    sb.escribir("grande.txt", &"x".repeat(5000))
        .expect("escribir");
    let (contenido, truncado) = sb.leer("grande.txt", 100).expect("leer");
    assert_eq!(contenido.len(), 100);
    assert!(truncado);
}

#[test]
fn ruta_presentable_incluye_raiz_y_quita_prefijo_verbatim() {
    let sb = sandbox_tmp("ruta");
    let presentable = sb.ruta_presentable("sub/nota.txt");
    /* Nunca debe aparecer el prefijo verbatim de Windows en el resumen. */
    assert!(!presentable.contains(r"\\?\"));
    /* Debe terminar en la ruta relativa y empezar con la raíz absoluta. */
    assert!(presentable.ends_with("sub\\nota.txt") || presentable.ends_with("sub/nota.txt"));
    assert!(presentable.contains("agente-sandbox-ruta"));
}

/* ===== [039A-3 P3] Vault: hook opcional de respaldo (fixture 4) ===== */

/// Hook de prueba: registra cada llamada (relativa, previo, nuevo) en un
/// Vec compartido. Devuelve `Ok(())` salvo `fallar` → error (para probar
/// que un respaldo que falla NO tumba la escritura: fail-open).
struct RespaldoRegistro {
    llamadas: std::sync::Mutex<Vec<(String, Vec<u8>, String)>>,
    fallar: bool,
}

impl super::RespaldoArchivos for RespaldoRegistro {
    fn respaldar(
        &self,
        relativa: &str,
        previo_bytes: &[u8],
        nuevo_contenido: &str,
    ) -> Result<(), crate::error::Error> {
        if self.fallar {
            return Err(crate::error::Error::Persistencia("fallo simulado".into()));
        }
        self.llamadas.lock().unwrap().push((
            relativa.to_string(),
            previo_bytes.to_vec(),
            nuevo_contenido.to_string(),
        ));
        Ok(())
    }
}

fn respaldo_llamadas(sb: &SandboxArchivos) -> std::sync::Arc<RespaldoRegistro> {
    let r = std::sync::Arc::new(RespaldoRegistro {
        llamadas: std::sync::Mutex::new(Vec::new()),
        fallar: false,
    });
    sb.con_respaldo(Some(r.clone()));
    r
}

#[test]
fn vault_sin_hook_es_noop_y_escribe_normal() {
    let sb = sandbox_tmp("vault-noop");
    // Sin con_respaldo → el hook no existe → escribir funciona igual.
    let escrita = sb.escribir("sub/nota.txt", "hola").expect("escribir");
    assert!(escrita.exists());
    let (contenido, _) = sb.leer("sub/nota.txt", 1024).expect("leer");
    assert_eq!(contenido, "hola");
}

#[test]
fn vault_respalda_previo_completo_y_relativa_normalizada() {
    let sb = sandbox_tmp("vault-hook");
    sb.escribir("sub/nota.txt", "original")
        .expect("escribir primera");
    let r = respaldo_llamadas(&sb);

    // Sobrescritura con ruta no canónica → la relativa debe quedar
    // normalizada ("sub/nota.txt", sin "./" ni backslashes). En Linux la
    // barra invertida es un carácter de nombre, no separador.
    let ruta_sucia = if cfg!(windows) { r".\sub\nota.txt" } else { "./sub/nota.txt" };
    sb.escribir(ruta_sucia, "cambiada")
        .expect("escribir segunda");
    let llamadas = r.llamadas.lock().unwrap();
    assert_eq!(llamadas.len(), 1);
    let (relativa, previo, nuevo) = &llamadas[0];
    assert_eq!(relativa, "sub/nota.txt");
    // Previo COMPLETO en bytes, no truncado ni vacío.
    assert_eq!(previo, b"original");
    assert_eq!(nuevo, "cambiada");
}

#[test]
fn vault_archivo_nuevo_respalda_previo_vacio() {
    let sb = sandbox_tmp("vault-nuevo");
    let r = respaldo_llamadas(&sb);
    // Archivo que no existía → previo_bytes vacío (caso "nuevo archivo").
    sb.escribir("nuevo.txt", "contenido").expect("escribir");
    let llamadas = r.llamadas.lock().unwrap();
    assert_eq!(llamadas.len(), 1);
    assert!(llamadas[0].1.is_empty());
    assert_eq!(llamadas[0].2, "contenido");
}

#[test]
fn vault_fallo_del_hook_no_tumba_la_escritura() {
    let sb = sandbox_tmp("vault-fallar");
    sb.escribir("nota.txt", "antes").expect("escribir antes");
    // Hook que falla: fail-open → la escritura continúa.
    let r = std::sync::Arc::new(RespaldoRegistro {
        llamadas: std::sync::Mutex::new(Vec::new()),
        fallar: true,
    });
    sb.con_respaldo(Some(r.clone()));
    sb.escribir("nota.txt", "después")
        .expect("escribir pese al fallo del hook");
    let (contenido, _) = sb.leer("nota.txt", 1024).expect("leer");
    assert_eq!(contenido, "después");
}

#[test]
fn vault_quita_hook_con_none() {
    let sb = sandbox_tmp("vault-quitar");
    sb.escribir("nota.txt", "v1").expect("escribir v1");
    let r = respaldo_llamadas(&sb);
    sb.escribir("nota.txt", "v2").expect("escribir v2");
    assert_eq!(r.llamadas.lock().unwrap().len(), 1);

    // Retirar el hook → ya no se respalda.
    sb.con_respaldo(None);
    sb.escribir("nota.txt", "v3").expect("escribir v3");
    assert_eq!(r.llamadas.lock().unwrap().len(), 1);
}

#[test]
fn glory_harness_es_secreto_y_no_se_escribe() {
    let sb = sandbox_tmp("vault-zona");
    // La zona interna está bloqueada para leer y escribir.
    assert!(sb.es_secreto(".glory-harness/backups/abc/nota.txt"));
    assert!(sb.es_secreto(".glory-harness"));
    assert!(sb.es_secreto(r".glory-harness\backups\x"));
    let err = sb
        .escribir(".glory-harness/backups/abc/nota.txt", "x")
        .unwrap_err();
    assert!(err.to_string().contains("lista negra"));
    // Archivo normal NO es secreto.
    assert!(!sb.es_secreto("notas.txt"));
    assert!(!sb.es_secreto("sub/.glory-harness-copia.txt"));
}
