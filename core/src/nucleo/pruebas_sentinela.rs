use super::*;

#[test]
fn por_defecto_esta_deshabilitada_y_no_engancha_nada() {
    let config = SentinelaConfig::default();
    assert!(!config.habilitada);
    assert!(config.evaluar_comando("git reset --hard").is_none());
    assert!(config
        .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n")
        .is_none());
}

#[test]
fn parsea_seccion_sentinela_y_rechaza_desconocidos() {
    let config = SentinelaConfig::desde_toml(
        r#"
[sentinela]
habilitada = true
pre_done = true
max_tokens = 120
bloquear_pipas_shell = false

[[sentinela.reglas]]
binario = "docker"
motivo = "docker no está permitido"
sugerencia = "usa el wrapper del taller"
"#,
    )
    .expect("toml válido");
    assert!(config.habilitada);
    assert!(config.pre_done);
    assert_eq!(config.max_tokens, 120);
    assert!(!config.bloquear_pipas_shell);
    assert_eq!(config.reglas.len(), 1);
    assert_eq!(config.reglas[0].binario, "docker");

    let sin_seccion = SentinelaConfig::desde_toml("otra = 1\n").expect("sin sección");
    assert!(!sin_seccion.habilitada);

    assert!(SentinelaConfig::desde_toml("[sentinela]\nhabilitada = true\nmax_tokens = 0\n").is_err());
    assert!(SentinelaConfig::desde_toml("[sentinela]\nhabilitada = true\ncampo_raro = 1\n").is_err());
}

#[test]
fn bloquea_comando_con_politica_y_respeta_interruptores() {
    let mut config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    let bloqueo = config.evaluar_comando("git reset --hard HEAD~1").expect("bloquea");
    assert!(!bloqueo.motivo.is_empty());
    assert!(!bloqueo.sugerencia.is_empty());
    assert!(config.evaluar_comando("git status --short").is_none());

    config.bloquear_git_destructivo = false;
    assert!(config.evaluar_comando("git reset --hard HEAD~1").is_none());

    config.bloquear_comandos = false;
    assert!(config.evaluar_comando("git reset --hard HEAD~1").is_none());

    let mut con_regla = SentinelaConfig {
        habilitada: true,
        reglas: vec![ReglaComandoConfig {
            binario: "docker".into(),
            motivo: "docker no está permitido".into(),
            sugerencia: "usa el wrapper".into(),
        }],
        ..SentinelaConfig::default()
    };
    let bloqueo = con_regla.evaluar_comando("docker ps").expect("regla configurable");
    assert_eq!(bloqueo.motivo, "docker no está permitido");
    con_regla.habilitada = false;
    assert!(con_regla.evaluar_comando("docker ps").is_none());
}

#[test]
fn analiza_escritura_y_devuelve_aviso_compacto() {
    let config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    let aviso = config
        .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n// TODO: validar\n")
        .expect("hallazgos");
    assert!(aviso.contains("panico-en-produccion-rs"), "{aviso}");
    assert!(aviso.contains("codigo-incompleto"), "{aviso}");
    assert!(config
        .analizar_archivo("src/limpio.rs", "pub fn suma(a: i32, b: i32) -> i32 { a + b }\n")
        .is_none());

    let sin_analisis = SentinelaConfig {
        habilitada: true,
        analizar_escrituras: false,
        ..SentinelaConfig::default()
    };
    assert!(sin_analisis
        .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n")
        .is_none());
}

#[test]
fn analiza_varios_archivos_y_mide_menos_de_5ms() {
    let config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    let archivos = vec![
        ("src/a.rs".to_owned(), "pub fn f() { let x = 1; x.unwrap(); }\n".to_owned()),
        ("src/b.ts".to_owned(), "export function f(x: any) { console.log(x); }\n".to_owned()),
    ];
    let aviso = config.analizar_archivos(&archivos).expect("hallazgos");
    assert!(aviso.contains("src/a.rs"), "{aviso}");
    assert!(aviso.contains("src/b.ts"), "{aviso}");

    let inicio = std::time::Instant::now();
    for _ in 0..20 {
        let _ = config.analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n");
    }
    let media_ms = inicio.elapsed().as_secs_f64() * 1000.0 / 20.0;
    assert!(media_ms < 5.0, "media {media_ms:.2} ms por archivo");
}

#[test]
fn override_textual_activa_y_desactiva() {
    let mut config = SentinelaConfig::default();
    config.aplicar_override("1");
    assert!(config.habilitada);
    config.aplicar_override("off");
    assert!(!config.habilitada);
    config.aplicar_override("otro");
    assert!(!config.habilitada);
}

#[test]
fn carga_archivo_y_ignora_errores_sin_romper() {
    let dir = std::env::temp_dir().join(format!(
        "gh-sentinela-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).expect("tmp");
    let ruta = dir.join(ARCHIVO_CONFIG);
    std::fs::write(&ruta, "[sentinela]\nhabilitada = true\npre_done = true\n").expect("write");
    let config = SentinelaConfig::cargar_archivo(&ruta);
    assert!(config.habilitada);
    assert!(config.pre_done);

    let rota = dir.join("rota.toml");
    std::fs::write(&rota, "[sentinela]\nhabilitada = true\ncampo_raro = 1\n").expect("write");
    let config = SentinelaConfig::cargar_archivo(&rota);
    assert!(!config.habilitada, "config inválida deja default seguro");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v64_lineas_tocadas_solo_suma_las_agregadas() {
    let diff = "@@ -3,4 +3,5 @@\n contexto\n-borrada\n+nueva uno\n+nueva dos\n contexto\n";
    let tocadas = lineas_tocadas(diff).expect("hunks");
    assert!(tocadas.contains(&4) && tocadas.contains(&5), "{tocadas:?}");
    assert!(!tocadas.contains(&3) && !tocadas.contains(&6), "{tocadas:?}");
    assert_eq!(tocadas.len(), 2);
    // Dos hunks: la numeración del lado nuevo se recalcula en cada cabecera.
    let dos = "@@ -1,2 +1,3 @@\n+uno\n dos\n+tres\n@@ -8,1 +9,2 @@\n ocho\n+nueve\n";
    let tocadas = lineas_tocadas(dos).expect("hunks");
    assert!(tocadas.contains(&1) && tocadas.contains(&3) && tocadas.contains(&10), "{tocadas:?}");
    assert_eq!(tocadas.len(), 3);
    // Sin hunks (aviso de diff omitido) no hay datos para filtrar.
    assert!(lineas_tocadas("AVISO: archivo demasiado grande para mostrar el diff (se omite).").is_none());
}

#[test]
fn v64_filtra_a_lineas_tocadas_deduplica_y_cuenta_resueltos() {
    let config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    let contenido = "pub fn f() {\n    let a = 1;\n    let b = a.unwrap();\n}\n// TODO: validar\n";
    let mut turno = SentinelaTurno::default();
    // Solo la línea 2 tocada: el `unwrap` de la 3 y el TODO de la 5 son deuda heredada.
    let solo2: HashSet<usize> = [2].into_iter().collect();
    let aviso = config
        .analizar_archivo_con("src/a.rs", contenido, Some(&solo2), &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 0), "{aviso:?}");
    assert!(aviso.texto.is_empty(), "{aviso:?}");
    // Sin filtro: aparecen los dos hallazgos y quedan anotados en el turno.
    let aviso = config
        .analizar_archivo_con("src/a.rs", contenido, None, &mut turno)
        .expect("aviso");
    assert_eq!(aviso.mostrados, 2, "{aviso:?}");
    assert!(aviso.texto.contains("panico-en-produccion-rs"), "{}", aviso.texto);
    assert!(aviso.texto.contains("codigo-incompleto"), "{}", aviso.texto);
    // Repetir la misma edición no repite el aviso (dedupe por `linea:regla`).
    let aviso = config
        .analizar_archivo_con("src/a.rs", contenido, None, &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 0), "{aviso:?}");
    assert!(aviso.texto.is_empty(), "{aviso:?}");
    // El modelo corrige el `unwrap`: cuenta como resuelto y el TODO sigue sin repetirse.
    let corregido = "pub fn f() {\n    let a = 1;\n    let b = a + 1;\n}\n// TODO: validar\n";
    let aviso = config
        .analizar_archivo_con("src/a.rs", corregido, None, &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 1), "{aviso:?}");
    assert!(aviso.texto.is_empty(), "{aviso:?}");
    // El archivo limpio ya no cuenta nada más.
    let limpio = "pub fn f() {\n    let a = 1;\n    let b = a + 1;\n}\n";
    let aviso = config
        .analizar_archivo_con("src/a.rs", limpio, None, &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 1), "{aviso:?}");
}
#[test]
fn v69_error_silenciado_no_marca_aserccion_con_else_raise() {
    let config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    // Idioma de aserción: el `except` vacío es el caso esperado y el `else` relanza.
    let asercion = "try:\n    crear(0)\nexcept ErrorCache:\n    pass\nelse:\n    raise AssertionError('aceptado')\n";
    let mut turno = SentinelaTurno::default();
    let aviso = config
        .analizar_archivo_con("verificar.py", asercion, None, &mut turno)
        .expect("aviso");
    assert_eq!(aviso.mostrados, 0, "{aviso:?}");
    // Sin `else` que relance, el `except: pass` sigue siendo un error tragado.
    let tragado = "try:\n    crear(0)\nexcept ErrorCache:\n    pass\n";
    let aviso = config
        .analizar_archivo_con("modulo.py", tragado, None, &mut turno)
        .expect("aviso");
    assert_eq!(aviso.mostrados, 1, "{aviso:?}");
    assert!(aviso.texto.contains("error-silenciado"), "{}", aviso.texto);
}

#[test]
fn v69_ruta_normalizada_dedupe_y_resueltos() {
    let config = SentinelaConfig {
        habilitada: true,
        ..SentinelaConfig::default()
    };
    let con_todo = "x = 1\n# TODO: validar\n";
    let mut turno = SentinelaTurno::default();
    let aviso = config
        .analizar_archivo_con("./src/a.py", con_todo, None, &mut turno)
        .expect("aviso");
    assert_eq!(aviso.mostrados, 1, "{aviso:?}");
    // Mismo archivo con otra ortografía: no repite el aviso y el contador es el mismo.
    let aviso = config
        .analizar_archivo_con("src\\a.py", con_todo, None, &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 0), "{aviso:?}");
    // Limpio con una tercera ortografía: cuenta como resuelto.
    let aviso = config
        .analizar_archivo_con("src/a.py", "x = 1\n", None, &mut turno)
        .expect("aviso");
    assert_eq!((aviso.mostrados, aviso.resueltos), (0, 1), "{aviso:?}");
}
