use super::*;

fn relleno_variado(n: usize) -> String {
    let mut estado = 123_456_789u64;
    (0..n)
        .map(|_| {
            estado = estado
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            char::from(b'a' + ((estado >> 33) % 26) as u8)
        })
        .collect()
}

fn bloque_repetible() -> String {
    "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGHIJKLMNOPQRSTUVWX".to_string()
}

#[test]
fn vacio_por_blancos() {
    assert!(texto_vacio(""));
    assert!(texto_vacio("   \n\t "));
    assert!(!texto_vacio("ok"));
}

#[test]
fn normalizacion_colapsa_y_minusculiza() {
    assert_eq!(normalizar("  Hola   MUNDO\n"), "hola mundo");
    assert_eq!(normalizar("Hola mundo"), normalizar("  hola  MUNDO "));
}

#[test]
fn repeticion_cuenta_solo_la_cola() {
    let viejas = vec![
        "respuesta vieja".to_string(),
        "igual que nueva".to_string(),
        "igual que nueva".to_string(),
    ];
    // Dos seguidas al final → 2 (la vieja intermedia corta el take_while
    // porque recorre desde el final hacia atrás: ["igual","igual","vieja"]).
    assert_eq!(veces_repetida("igual que nueva", &viejas), 2);
}

#[test]
fn repeticion_ignora_distintas_y_vacias() {
    let viejas = vec!["una cosa".to_string(), "otra cosa".to_string()];
    assert_eq!(veces_repetida("tercera cosa", &viejas), 0);
    assert_eq!(veces_repetida("   ", &viejas), 0);
    assert_eq!(veces_repetida("", &[]), 0);
}

#[test]
fn repeticion_una_sola() {
    let viejas = vec!["mismo texto".to_string()];
    assert_eq!(veces_repetida("Mismo texto", &viejas), 1);
}

#[test]
fn default_activo_con_umbral_2() {
    let g = GuardasTurno::default();
    assert!(g.habilitadas && g.reintento_vacio);
    assert_eq!(g.umbral_repeticion, 2);
    assert_eq!(g.doom_loop_repeticiones, 4);
}

#[test]
fn reintento_vacio_una_sola_vez_y_respeta_config() {
    let g = GuardasTurno::default();
    assert!(decidir_reintento_vacio(&g, false));
    assert!(
        !decidir_reintento_vacio(&g, true),
        "solo un reintento por turno"
    );
    let desactivado = GuardasTurno {
        habilitadas: false,
        ..GuardasTurno::default()
    };
    assert!(!decidir_reintento_vacio(&desactivado, false));
    let sin_reintento = GuardasTurno {
        reintento_vacio: false,
        ..GuardasTurno::default()
    };
    assert!(!decidir_reintento_vacio(&sin_reintento, false));
}

#[test]
fn aviso_por_repeticion_solo_al_superar_umbral() {
    let recientes = vec!["mismo texto".to_string(), "mismo texto".to_string()];
    assert!(aviso_por_repeticion("Mismo texto", &recientes, 2).is_some());
    assert!(
        aviso_por_repeticion("Mismo texto", &recientes, 3).is_none(),
        "3 repetidas seguidas necesarias para umbral 3"
    );
    assert!(
        aviso_por_repeticion("Mismo texto", &recientes, 0).is_none(),
        "umbral 0 = guarda apagada"
    );
    assert!(
        aviso_por_repeticion("texto distinto", &recientes, 2).is_none(),
        "respuesta nueva sin repetición no avisa"
    );
}

#[test]
fn doom_loop_avisa_y_corta_repeticion_identica() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
    for _ in 0..3 {
        assert_eq!(
            observar_tool(&mut e, &f, "mismo resultado", &g),
            AccionDoomLoop::Continuar
        );
    }
    assert!(matches!(
        observar_tool(&mut e, &f, "mismo resultado", &g),
        AccionDoomLoop::Avisar(_)
    ));
    assert!(matches!(
        observar_tool(&mut e, &f, "mismo resultado", &g),
        AccionDoomLoop::Cortar(_)
    ));
}

#[test]
fn doom_loop_fallos_distintos_no_cortan() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    for i in 0..8 {
        let f = firma_tool("comando", &serde_json::json!({"cmd": i}));
        let r = format!("(ERROR) fallo distinto {i}");
        assert_eq!(
            observar_tool(&mut e, &f, &r, &g),
            AccionDoomLoop::Continuar
        );
    }
}

#[test]
fn doom_loop_resultado_cambiante_no_corta() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("comando", &serde_json::json!({"cmd": "poll"}));
    for i in 0..10 {
        let r = format!("salida viva {i}");
        assert_eq!(
            observar_tool(&mut e, &f, &r, &g),
            AccionDoomLoop::Continuar
        );
    }
}

#[test]
fn doom_loop_mismo_error_repetido_avisa_y_corta() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("comando", &serde_json::json!({"cmd": "roto"}));
    for _ in 0..3 {
        assert_eq!(
            observar_tool(&mut e, &f, "(ERROR) mismo fallo", &g),
            AccionDoomLoop::Continuar
        );
    }
    assert!(matches!(
        observar_tool(&mut e, &f, "(ERROR) mismo fallo", &g),
        AccionDoomLoop::Avisar(_)
    ));
    assert!(matches!(
        observar_tool(&mut e, &f, "(ERROR) mismo fallo", &g),
        AccionDoomLoop::Cortar(_)
    ));
}

#[test]
fn doom_loop_se_resetea_con_progreso() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
    for _ in 0..3 {
        assert_eq!(
            observar_tool(&mut e, &f, "resultado A", &g),
            AccionDoomLoop::Continuar
        );
    }
    assert!(matches!(
        observar_tool(&mut e, &f, "resultado A", &g),
        AccionDoomLoop::Avisar(_)
    ));
    assert_eq!(
        observar_tool(&mut e, &f, "resultado B", &g),
        AccionDoomLoop::Continuar
    );
    assert_eq!(e.repeticiones, 1);
    assert!(!e.avisado_repeticion);
    let otra = firma_tool("file_read", &serde_json::json!({"ruta": "b"}));
    assert_eq!(
        observar_tool(&mut e, &otra, "resultado B", &g),
        AccionDoomLoop::Continuar
    );
    assert_eq!(e.repeticiones, 1);
}

#[test]
fn doom_loop_umbral_configurable() {
    let g = GuardasTurno {
        doom_loop_repeticiones: 2,
        ..GuardasTurno::default()
    };
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
    assert_eq!(
        observar_tool(&mut e, &f, "igual", &g),
        AccionDoomLoop::Continuar
    );
    assert!(matches!(
        observar_tool(&mut e, &f, "igual", &g),
        AccionDoomLoop::Avisar(_)
    ));
    assert!(matches!(
        observar_tool(&mut e, &f, "igual", &g),
        AccionDoomLoop::Cortar(_)
    ));
}

#[test]
fn doom_loop_desactivado() {
    let g = GuardasTurno {
        habilitadas: false,
        ..GuardasTurno::default()
    };
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
    for _ in 0..10 {
        assert_eq!(
            observar_tool(&mut e, &f, "igual", &g),
            AccionDoomLoop::Continuar
        );
    }
    let g0 = GuardasTurno {
        doom_loop_repeticiones: 0,
        ..GuardasTurno::default()
    };
    for _ in 0..10 {
        assert_eq!(
            observar_tool(&mut e, &f, "igual", &g0),
            AccionDoomLoop::Continuar
        );
    }
}

#[test]
fn doom_loop_lote_avisa_antes_de_cortar() {
    let g = GuardasTurno::default();
    let mut e = DoomLoopEstado::default();
    let f = firma_tool("file_read", &serde_json::json!({"ruta": "a"}));
    let acciones: Vec<_> = (0..5)
        .map(|_| observar_tool(&mut e, &f, "igual", &g))
        .collect();
    assert!(matches!(acciones[3], AccionDoomLoop::Avisar(_)));
    assert!(matches!(acciones[4], AccionDoomLoop::Cortar(_)));
    assert!(
        matches!(resolver_lote(&acciones), AccionDoomLoop::Avisar(_)),
        "el aviso del lote gana al corte del mismo turno"
    );
    assert!(matches!(
        resolver_lote(&[observar_tool(&mut e, &f, "igual", &g)]),
        AccionDoomLoop::Cortar(_)
    ));
}

#[test]
fn resolver_lote_sin_acciones_continua() {
    assert_eq!(resolver_lote(&[]), AccionDoomLoop::Continuar);
    assert_eq!(
        resolver_lote(&[AccionDoomLoop::Continuar]),
        AccionDoomLoop::Continuar
    );
    assert!(matches!(
        resolver_lote(&[AccionDoomLoop::Cortar("x".into())]),
        AccionDoomLoop::Cortar(_)
    ));
}

#[test]
fn chanting_ignora_texto_corto_o_variado() {
    assert!(detectar_chanting("hola").is_none());
    assert!(detectar_chanting(&relleno_variado(500)).is_none());
}

#[test]
fn chanting_detecta_ventana_repetida() {
    let bloque = bloque_repetible();
    assert_eq!(bloque.chars().count(), CHANTING_VENTANA_CHARS);
    let texto = format!("{}{}", bloque.repeat(5), relleno_variado(100));
    assert_eq!(texto.chars().count(), 400);
    assert!(detectar_chanting(&texto).is_some());
}

#[test]
fn chanting_ignora_repeticion_que_no_cubre_mitad() {
    let bloque = bloque_repetible();
    let texto = format!("{}{}", bloque.repeat(5), relleno_variado(1000));
    assert!(detectar_chanting(&texto).is_none());
}

#[test]
fn guarda_chanting_avisa_una_vez_y_limita_buffer() {
    let bloque = bloque_repetible();
    let mut g = GuardaChanting::nuevo();
    let mut avisos = 0;
    for _ in 0..10 {
        if g.empujar(&bloque).is_some() {
            avisos += 1;
        }
    }
    assert_eq!(avisos, 1);
    assert!(g.texto().chars().count() <= CHANTING_MAX_BUFFER);
    assert!(g.empujar(&bloque).is_none(), "no repite el aviso");
}

#[test]
fn guarda_chanting_no_avisa_texto_variado() {
    let mut g = GuardaChanting::nuevo();
    let variado = relleno_variado(1200);
    for trozo in variado.as_bytes().chunks(37) {
        let texto = std::str::from_utf8(trozo).expect("ascii");
        assert!(g.empujar(texto).is_none());
    }
    assert!(g.texto().chars().count() <= CHANTING_MAX_BUFFER);
}

#[test]
fn cierre_sin_edicion_detecta_aplazo_y_afirmacion() {
    assert!(texto_aplaza_trabajo(
        "PENDIENTE: aplicar los cambios. Si quieres, lo hago en el próximo turno."
    ));
    assert!(texto_aplaza_trabajo(
        "No llegué a editar archivos: agoté el límite leyendo el código."
    ));
    assert!(!texto_aplaza_trabajo(
        "Listo: los cambios están aplicados y los tests pasan."
    ));
    /* [V53] Cierre real de hy4-flash en el dogfood: anuncia el cambio y pide
     * confirmación sin haber editado (file_patch fallido). */
    assert!(texto_aplaza_trabajo(
        "Voy a modificar `scripts/bench/jcode_bench.py` y añadir los tests. ¿Confirmas los cambios?"
    ));
    assert!(texto_aplaza_trabajo(
        "Voy a implementar `--ref` en `jcode_bench.py`. ¿Confirmas que aplique estos cambios?"
    ));
    assert!(texto_aplaza_trabajo("¿Quieres que lo aplique ahora?"));
    assert!(texto_aplaza_trabajo("Quedo a la espera de tu confirmación."));
    assert!(texto_aplaza_trabajo("Shall I apply these changes?"));
    assert!(!texto_aplaza_trabajo("Los tests pasan y el cambio está en el archivo."));
    assert!(texto_afirma_edicion("He aplicado los cambios en jcode_bench.py"));
    assert!(texto_afirma_edicion("I've updated the file"));
    assert!(!texto_afirma_edicion("Voy a revisar el archivo"));
}

#[test]
fn peticion_pide_edicion_solo_con_verbos_de_cambio() {
    assert!(peticion_pide_edicion(
        "Añade --ref a jcode_bench.py y ejecuta las pruebas"
    ));
    assert!(peticion_pide_edicion("fix the failing test in bench_v2.py"));
    assert!(!peticion_pide_edicion("¿Cómo funciona el bucle del turno?"));
    assert!(!peticion_pide_edicion("Explica qué hace este archivo"));
}

#[test]
fn reintento_sin_edicion_una_sola_vez_y_respeta_config() {
    let g = GuardasTurno::default();
    assert!(g.reintento_sin_edicion);
    let peticion = "Añade --ref a jcode_bench.py";
    let aplazo = "PENDIENTE: aplicar los cambios. Si quieres, lo hago en el próximo turno.";
    assert_eq!(
        decidir_reintento_sin_edicion(&g, false, false, true, aplazo, peticion),
        Some(aviso_sin_edicion())
    );
    assert_eq!(
        decidir_reintento_sin_edicion(&g, true, false, true, aplazo, peticion),
        None,
        "solo un reintento por turno"
    );
    assert_eq!(
        decidir_reintento_sin_edicion(&g, false, true, true, aplazo, peticion),
        None,
        "si hubo edición no aplica"
    );
    assert_eq!(
        decidir_reintento_sin_edicion(&g, false, false, false, aplazo, peticion),
        None,
        "modo plan/meta no edita"
    );
    assert_eq!(
        decidir_reintento_sin_edicion(&g, false, false, true, aplazo, "¿Cómo funciona el bucle?"),
        None,
        "pregunta sin edición"
    );
    assert_eq!(
        decidir_reintento_sin_edicion(
            &g,
            false,
            false,
            true,
            "Listo: los cambios están aplicados y los tests pasan.",
            peticion
        ),
        None,
        "cierre normal"
    );
    let desactivado = GuardasTurno {
        habilitadas: false,
        ..GuardasTurno::default()
    };
    assert_eq!(
        decidir_reintento_sin_edicion(&desactivado, false, false, true, aplazo, peticion),
        None
    );
    let sin = GuardasTurno {
        reintento_sin_edicion: false,
        ..GuardasTurno::default()
    };
    assert_eq!(
        decidir_reintento_sin_edicion(&sin, false, false, true, aplazo, peticion),
        None
    );
}

#[test]
fn reintento_sin_edicion_avisa_si_afirma_haber_editado() {
    let g = GuardasTurno::default();
    let aviso = decidir_reintento_sin_edicion(
        &g,
        false,
        false,
        true,
        "He aplicado los cambios en el archivo",
        "corrige el bug de bench_v2.py",
    );
    assert_eq!(aviso, Some(aviso_edicion_no_aplicada()));
}

#[test]
fn revision_final_es_opt_in_y_una_sola_pasada() {
    let peticion = "Implementa el parser según docs/formato.md";
    let texto = "Listo: implementé el parser y los tests visibles pasan.";
    let por_defecto = GuardasTurno::default();
    assert!(!por_defecto.revision_final, "opt-in: apagada por defecto");
    assert_eq!(
        decidir_revision_final(&por_defecto, false, true, true, texto, peticion),
        None
    );
    let g = GuardasTurno {
        revision_final: true,
        ..GuardasTurno::default()
    };
    assert_eq!(
        decidir_revision_final(&g, false, true, true, texto, peticion),
        Some(aviso_revision_final())
    );
    assert_eq!(
        decidir_revision_final(&g, true, true, true, texto, peticion),
        None,
        "solo una pasada de revisión por turno"
    );
    assert_eq!(
        decidir_revision_final(&g, false, false, true, texto, peticion),
        None,
        "sin ediciones no hay nada que revisar"
    );
    assert_eq!(
        decidir_revision_final(&g, false, true, false, texto, peticion),
        None,
        "en modo plan/meta no se revisa"
    );
    assert_eq!(
        decidir_revision_final(&g, false, true, true, "   ", peticion),
        None,
        "texto vacío lo cubre la guarda de vacío"
    );
    assert_eq!(
        decidir_revision_final(&g, false, true, true, texto, "¿Qué hace este módulo?"),
        None,
        "una pregunta no pide cambios"
    );
    let desactivado = GuardasTurno {
        habilitadas: false,
        revision_final: true,
        ..GuardasTurno::default()
    };
    assert_eq!(
        decidir_revision_final(&desactivado, false, true, true, texto, peticion),
        None
    );
}
