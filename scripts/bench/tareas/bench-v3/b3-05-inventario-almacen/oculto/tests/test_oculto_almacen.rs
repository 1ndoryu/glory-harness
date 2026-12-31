use almacen::{
    cargar_existencias, formatear_existencias, listar_reposicion, ErrorAlmacen, Existencia,
};

fn existencia(codigo: &str, original: &str, pasillo: &str, cantidad: u32, minimo: u32) -> Existencia {
    Existencia {
        codigo: codigo.to_string(),
        codigo_original: original.to_string(),
        pasillo: pasillo.to_string(),
        cantidad,
        minimo,
    }
}

#[test]
fn carga_omite_blancas_y_conserva_orden() {
    let texto = "  ab-1 ;  Pasillo   Norte ; 10 ; 4 \r\n\r\n   \nZ9;otro;0;0004\nab-2;sur;100000;100000";
    let existencias = cargar_existencias(texto).expect("texto válido");
    assert_eq!(existencias, vec![
        existencia("AB-1", "ab-1", "pasillo norte", 10, 4),
        existencia("Z9", "Z9", "otro", 0, 4),
        existencia("AB-2", "ab-2", "sur", 100000, 100000),
    ]);
}

#[test]
fn normaliza_codigo_y_pasillo_y_conserva_original() {
    let existencias = cargar_existencias("  Ab-Cd9 ;  Pasillo   Norte ;1;1\n-zz;norte;1;1\na--b;norte;1;1")
        .expect("texto válido");
    assert_eq!(existencias[0].codigo, "AB-CD9");
    assert_eq!(existencias[0].codigo_original, "Ab-Cd9");
    assert_eq!(existencias[0].pasillo, "pasillo norte");
    assert_eq!(existencias[1].codigo, "-ZZ");
    assert_eq!(existencias[1].codigo_original, "-zz");
    assert_eq!(existencias[2].codigo, "A--B");
    assert_eq!(existencias[2].codigo_original, "a--b");
    let unicode = cargar_existencias("x1;  Pasillo   Á  ;1;1").expect("texto válido");
    assert_eq!(unicode[0].pasillo, "pasillo Á");
}

#[test]
fn tipo_de_retorno_y_entradas_vacias() {
    let vacio: Result<Vec<Existencia>, ErrorAlmacen> = cargar_existencias("");
    assert_eq!(vacio, Ok(vec![]));
    assert_eq!(cargar_existencias("\n\n   \n"), Ok(vec![]));
    let texto: String = formatear_existencias(&[]);
    assert_eq!(texto, "");
    let lista: Vec<String> = listar_reposicion(&[]);
    assert!(lista.is_empty());
}

#[test]
fn errores_de_campos() {
    for caso in ["ab-1;norte;1", "ab-1;norte;1;2;extra", "solo", "a;b;c;d;e;f"] {
        assert_eq!(cargar_existencias(caso), Err(ErrorAlmacen::Campos { linea: 1 }), "caso: {caso}");
    }
    assert_eq!(cargar_existencias("\nab-1;norte;1"), Err(ErrorAlmacen::Campos { linea: 2 }));
}

#[test]
fn codigo_invalido() {
    let casos = [
        ";norte;1;2",
        "ab_1;norte;1;2",
        "á;norte;1;2",
        "ab 1;norte;1;2",
        "ab.1;norte;1;2",
        "ab/1;norte;1;2",
    ];
    for caso in casos {
        assert_eq!(cargar_existencias(caso), Err(ErrorAlmacen::Codigo { linea: 1 }), "caso: {caso}");
    }
}

#[test]
fn pasillo_invalido() {
    for caso in ["ab-1;   ;1;2", "ab-1;;1;2"] {
        assert_eq!(cargar_existencias(caso), Err(ErrorAlmacen::Pasillo { linea: 1 }), "caso: {caso}");
    }
}

#[test]
fn cantidad_invalida() {
    let casos = [
        "ab-1;norte;;2",
        "ab-1;norte;-1;2",
        "ab-1;norte;+1;2",
        "ab-1;norte;1.5;2",
        "ab-1;norte;abc;2",
        "ab-1;norte;100001;2",
        "ab-1;norte;4294967296;2",
        "ab-1;norte;１;2",
    ];
    for caso in casos {
        assert_eq!(cargar_existencias(caso), Err(ErrorAlmacen::Cantidad { linea: 1 }), "caso: {caso}");
    }
}

#[test]
fn minimo_invalido() {
    let casos = [
        "ab-1;norte;1;",
        "ab-1;norte;1;-1",
        "ab-1;norte;1;100001",
        "ab-1;norte;1;abc",
        "ab-1;norte;1; 1 2",
    ];
    for caso in casos {
        assert_eq!(cargar_existencias(caso), Err(ErrorAlmacen::Minimo { linea: 1 }), "caso: {caso}");
    }
}

#[test]
fn valores_borde_validos() {
    let existencias = cargar_existencias("a;n;0;0\nb;n;100000;100000\nc;n;0004;000000")
        .expect("texto válido");
    assert_eq!((existencias[0].cantidad, existencias[0].minimo), (0, 0));
    assert_eq!((existencias[1].cantidad, existencias[1].minimo), (100000, 100000));
    assert_eq!((existencias[2].cantidad, existencias[2].minimo), (4, 0));
}

#[test]
fn prioridad_de_errores() {
    assert_eq!(cargar_existencias("ab_1;;abc;xyz"), Err(ErrorAlmacen::Codigo { linea: 1 }));
    assert_eq!(cargar_existencias("ab-1;;abc;xyz"), Err(ErrorAlmacen::Pasillo { linea: 1 }));
    assert_eq!(cargar_existencias("ab-1;norte;abc;xyz"), Err(ErrorAlmacen::Cantidad { linea: 1 }));
    assert_eq!(cargar_existencias("ab-1;norte;1;xyz"), Err(ErrorAlmacen::Minimo { linea: 1 }));
    assert_eq!(cargar_existencias("ab-1;norte;1"), Err(ErrorAlmacen::Campos { linea: 1 }));
    assert_eq!(
        cargar_existencias("ab-1;norte;1;2\nAB-1;;abc;xyz"),
        Err(ErrorAlmacen::Pasillo { linea: 2 })
    );
}

#[test]
fn duplicado_por_codigo_normalizado() {
    assert_eq!(
        cargar_existencias("ab-1;norte;1;2\nAB-1;sur;3;4"),
        Err(ErrorAlmacen::Duplicado { linea: 2 })
    );
    assert_eq!(
        cargar_existencias("ab-1;norte;1;2\n\n  \nab-1;sur;3;4"),
        Err(ErrorAlmacen::Duplicado { linea: 4 })
    );
    assert_eq!(
        cargar_existencias("ab-1;norte;1;2\nab-2;norte;1;2\nAB-1;sur;3;4"),
        Err(ErrorAlmacen::Duplicado { linea: 3 })
    );
}

#[test]
fn listar_reposicion_orden_y_filtro() {
    let existencias = cargar_existencias(
        "aa-1;norte;3;5\nbb-2;sur;0;5\ncc-3;sur;9;9\ndd-4;este;2;10\nee-5;oeste;4;10",
    )
    .expect("texto válido");
    assert_eq!(listar_reposicion(&existencias), vec![
        "DD-4".to_string(),
        "EE-5".to_string(),
        "BB-2".to_string(),
        "AA-1".to_string(),
    ]);
    let empate = cargar_existencias("zz-1;norte;1;3\nmm-2;sur;2;4\nkk-3;este;0;2")
        .expect("texto válido");
    assert_eq!(listar_reposicion(&empate), vec![
        "KK-3".to_string(),
        "MM-2".to_string(),
        "ZZ-1".to_string(),
    ]);
}

#[test]
fn listar_reposicion_con_existencias_manuales() {
    let manual = vec![
        existencia("Z-1", "z-1", "norte", 5, 5),
        existencia("A-2", "a-2", "norte", 4, 5),
        existencia("M-3", "m-3", "sur", 0, 3),
    ];
    assert_eq!(listar_reposicion(&manual), vec!["M-3".to_string(), "A-2".to_string()]);
}

#[test]
fn formatear_existencias_orden_y_forma() {
    let existencias = cargar_existencias("bb-2;sur;2;5\naa-1;norte;10;4\naa-1x;este;1;1")
        .expect("texto válido");
    let texto = formatear_existencias(&existencias);
    assert_eq!(
        texto,
        "codigo|pasillo|cantidad|minimo\nAA-1|norte|10|4\nAA-1X|este|1|1\nBB-2|sur|2|5"
    );
    assert!(!texto.ends_with('\n'));
}

#[test]
fn formatear_existencias_con_manuales_y_empates() {
    let manual = vec![
        existencia("AB-1", "ab-1", "sur", 1, 1),
        existencia("AB-1", "AB-1", "norte", 2, 2),
    ];
    assert_eq!(
        formatear_existencias(&manual),
        "codigo|pasillo|cantidad|minimo\nAB-1|norte|2|2\nAB-1|sur|1|1"
    );
}
