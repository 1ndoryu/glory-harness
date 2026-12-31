use facturas::{
    cargar_facturas, formatear_resumen, resumir_facturas, ErrorFactura, Estado, Factura, Resumen,
};

fn factura(numero: &str, fecha: &str, estado: Estado, importe: u32, cliente: &str) -> Factura {
    Factura {
        numero: numero.to_string(),
        fecha: fecha.to_string(),
        estado,
        importe_centavos: importe,
        cliente: cliente.to_string(),
    }
}

fn error_de(texto: &str) -> ErrorFactura {
    match cargar_facturas(texto) {
        Ok(_) => panic!("se esperaba error para {texto:?}"),
        Err(error) => error,
    }
}

#[test]
fn carga_omite_blancas_y_conserva_orden() {
    let texto = "  F-1 | 2026-01-05 | EmItIdA | 00100 |  Acme  Corp \r\n\r\n   \nF-2|2026-01-06|pagada|0|Beta\nF-1|2024-02-29|anulada|999999999|Acme  Corp";
    let facturas = cargar_facturas(texto).expect("texto válido");
    assert_eq!(facturas, vec![
        factura("F-1", "2026-01-05", Estado::Emitida, 100, "Acme  Corp"),
        factura("F-2", "2026-01-06", Estado::Pagada, 0, "Beta"),
        factura("F-1", "2024-02-29", Estado::Anulada, 999_999_999, "Acme  Corp"),
    ]);
}

#[test]
fn normaliza_estado_y_conserva_numero_y_cliente() {
    let texto = "  fac 01/ñ | 2026-01-05 | EMITIDA | 5 |  Ácme   S.A. \nF-2|2026-01-05|PagAda|5|Zeta\nF-3|2026-01-05|AnUlAdA|5|Alfa";
    let facturas = cargar_facturas(texto).expect("texto válido");
    assert_eq!(facturas[0].numero, "fac 01/ñ");
    assert_eq!(facturas[0].cliente, "Ácme   S.A.");
    assert_eq!(facturas[0].estado, Estado::Emitida);
    assert_eq!(facturas[1].estado, Estado::Pagada);
    assert_eq!(facturas[2].estado, Estado::Anulada);
    assert_eq!(facturas[0].fecha, "2026-01-05");
}

#[test]
fn fechas_validas_en_bordes() {
    let fechas = [
        "2000-02-29", "2004-02-29", "2024-02-29", "2096-02-29",
        "2000-01-01", "2099-12-31", "2026-04-30", "2026-12-31",
    ];
    for fecha in fechas {
        let texto = format!("F-1|{fecha}|emitida|1|A");
        let facturas = cargar_facturas(&texto).expect("fecha válida");
        assert_eq!(facturas[0].fecha, fecha);
    }
}

#[test]
fn fechas_invalidas() {
    let invalidas = [
        "1999-12-31", "2100-01-01", "2100-02-29", "2023-02-29",
        "2026-02-29", "2026-04-31", "2026-13-01", "2026-00-10",
        "2026-01-00", "2026-1-05", "2026-01-5", "05-01-2026",
        "2026/01/05", "2026-01-05x", "2026-01-0a", "26-01-05-0",
        "2026-01-32", "2000-02-30", "2024-02-30", "２０２６-01-05",
        "2026-01-05-",
    ];
    for fecha in invalidas {
        let texto = format!("F-1|{fecha}|emitida|1|A");
        assert_eq!(error_de(&texto), ErrorFactura::Fecha { linea: 1 }, "{fecha:?}");
    }
}

#[test]
fn estados_validos() {
    let casos = [
        ("emitida", Estado::Emitida),
        ("EMITIDA", Estado::Emitida),
        ("Pagada", Estado::Pagada),
        ("pAgAdA", Estado::Pagada),
        ("anulada", Estado::Anulada),
        ("ANULADA", Estado::Anulada),
    ];
    for (texto, esperado) in casos {
        let lineas = format!("F-1|2026-01-05|{texto}|1|A");
        let facturas = cargar_facturas(&lineas).expect("estado válido");
        assert_eq!(facturas[0].estado, esperado, "{texto}");
    }
}

#[test]
fn estados_invalidos() {
    let invalidos = [
        "", "emitido", "pagado", "cancelada", "emitidas", "0",
        "emitida1", "pagada!", "emi tida", "ｅmitida",
    ];
    for estado in invalidos {
        let texto = format!("F-1|2026-01-05|{estado}|1|A");
        assert_eq!(error_de(&texto), ErrorFactura::Estado { linea: 1 }, "{estado:?}");
    }
}

#[test]
fn importes_validos() {
    let casos = [
        ("0", 0),
        ("000", 0),
        ("00100", 100),
        ("12050", 12050),
        ("999999999", 999_999_999),
        ("000999999999", 999_999_999),
    ];
    for (texto, esperado) in casos {
        let lineas = format!("F-1|2026-01-05|emitida|{texto}|A");
        let facturas = cargar_facturas(&lineas).expect("importe válido");
        assert_eq!(facturas[0].importe_centavos, esperado, "{texto}");
    }
}

#[test]
fn importes_invalidos() {
    let invalidos = [
        "", "-1", "+1", "1.5", "1,5", "1 000", "abc", "1000000000",
        "99999999999999999999", "１０", "1e3", "0x10", "1_000",
    ];
    for importe in invalidos {
        let texto = format!("F-1|2026-01-05|emitida|{importe}|A");
        assert_eq!(error_de(&texto), ErrorFactura::Importe { linea: 1 }, "{importe:?}");
    }
}

#[test]
fn campos_y_linea() {
    assert_eq!(error_de("F-1|2026-01-05|emitida|1"), ErrorFactura::Campos { linea: 1 });
    assert_eq!(error_de("F-1|2026-01-05|emitida|1|A|extra"), ErrorFactura::Campos { linea: 1 });
    assert_eq!(error_de("solo"), ErrorFactura::Campos { linea: 1 });
    assert_eq!(error_de("\n\nF-1|2026-01-05|emitida|1"), ErrorFactura::Campos { linea: 3 });
    assert_eq!(
        error_de("F-1|2026-01-05|emitida|1|A\r\n\r\n   \nF-2|2026-01-05|emitida|abc|B"),
        ErrorFactura::Importe { linea: 4 }
    );
    assert_eq!(
        error_de("F-1|2026-01-05|emitida|1|A\nF-2|2026-01-05|emitida|1"),
        ErrorFactura::Campos { linea: 2 }
    );
    assert_eq!(
        error_de("   \n  F-1 | 2026-01-05 | emitida | 1 "),
        ErrorFactura::Campos { linea: 2 }
    );
}

#[test]
fn prioridad_de_errores() {
    assert_eq!(error_de("|2026-13-01|rara|abc|"), ErrorFactura::Numero { linea: 1 });
    assert_eq!(error_de("F-1|2026-13-01|rara|abc|"), ErrorFactura::Fecha { linea: 1 });
    assert_eq!(error_de("F-1|2026-01-05|rara|abc|"), ErrorFactura::Estado { linea: 1 });
    assert_eq!(error_de("F-1|2026-01-05|emitida|abc|"), ErrorFactura::Importe { linea: 1 });
    assert_eq!(error_de("F-1|2026-01-05|emitida|1|   "), ErrorFactura::Cliente { linea: 1 });
    assert_eq!(error_de("|2026-01-05|emitida|1|A|extra"), ErrorFactura::Campos { linea: 1 });
}

#[test]
fn texto_vacio_y_blancas() {
    assert_eq!(cargar_facturas(""), Ok(Vec::new()));
    assert_eq!(cargar_facturas("\n\n  \n\t\n"), Ok(Vec::new()));
    assert_eq!(cargar_facturas("F-1|2026-01-05|emitida|1|A\n").map(|f| f.len()), Ok(1));
    assert_eq!(cargar_facturas("F-1|2026-01-05|emitida|1|A\r\n").map(|f| f.len()), Ok(1));
}

#[test]
fn resumen_vacio_y_solo_anuladas() {
    assert_eq!(
        resumir_facturas(&[]),
        Resumen { total_centavos: 0, por_cliente: vec![] }
    );
    let facturas = vec![
        factura("F-1", "2026-01-05", Estado::Anulada, 500, "Acme"),
        factura("F-2", "2026-01-05", Estado::Anulada, 1, "Beta"),
    ];
    assert_eq!(
        resumir_facturas(&facturas),
        Resumen { total_centavos: 0, por_cliente: vec![] }
    );
}

#[test]
fn resumen_suma_agrupa_y_ordena() {
    let facturas = vec![
        factura("F-1", "2026-01-05", Estado::Emitida, 100, "Zeta"),
        factura("F-2", "2026-01-05", Estado::Pagada, 250, "Alfa"),
        factura("F-3", "2026-01-05", Estado::Anulada, 999, "Zeta"),
        factura("F-4", "2026-01-06", Estado::Emitida, 50, "Alfa"),
        factura("F-5", "2026-01-06", Estado::Pagada, 1, "ñandú"),
        factura("F-6", "2026-01-06", Estado::Emitida, 7, "Ácme"),
        factura("F-7", "2026-01-06", Estado::Anulada, 1, "SoloAnulada"),
    ];
    let resumen = resumir_facturas(&facturas);
    assert_eq!(resumen.total_centavos, 408);
    assert_eq!(resumen.por_cliente, vec![
        ("Alfa".to_string(), 300),
        ("Zeta".to_string(), 100),
        ("Ácme".to_string(), 7),
        ("ñandú".to_string(), 1),
    ]);
}

#[test]
fn resumen_incluye_cliente_con_cero() {
    let facturas = vec![
        factura("F-1", "2026-01-05", Estado::Pagada, 0, "Cero"),
        factura("F-2", "2026-01-05", Estado::Anulada, 0, "Nada"),
    ];
    let resumen = resumir_facturas(&facturas);
    assert_eq!(
        resumen,
        Resumen { total_centavos: 0, por_cliente: vec![("Cero".to_string(), 0)] }
    );
}

#[test]
fn resumen_no_modifica_entrada() {
    let facturas = vec![
        factura("F-2", "2026-01-05", Estado::Emitida, 10, "Zeta"),
        factura("F-1", "2026-01-05", Estado::Pagada, 20, "Alfa"),
    ];
    let copia = facturas.clone();
    let resumen = resumir_facturas(&facturas);
    assert_eq!(facturas, copia);
    assert_eq!(
        resumen.por_cliente,
        vec![("Alfa".to_string(), 20), ("Zeta".to_string(), 10)]
    );
}

#[test]
fn formatear_resumen_casos() {
    assert_eq!(
        formatear_resumen(&Resumen { total_centavos: 0, por_cliente: vec![] }),
        ""
    );
    assert_eq!(
        formatear_resumen(&Resumen { total_centavos: 5, por_cliente: vec![] }),
        ""
    );
    assert_eq!(
        formatear_resumen(&Resumen {
            total_centavos: 7,
            por_cliente: vec![("X".to_string(), 7)],
        }),
        "TOTAL|7\nX|7"
    );
    let texto = formatear_resumen(&Resumen {
        total_centavos: 401,
        por_cliente: vec![("Alfa".to_string(), 300), ("Zeta".to_string(), 101)],
    });
    assert_eq!(texto, "TOTAL|401\nAlfa|300\nZeta|101");
    assert!(!texto.ends_with('\n'));
}

#[test]
fn formatear_resumen_no_reordena() {
    let resumen = Resumen {
        total_centavos: 10,
        por_cliente: vec![("Zeta".to_string(), 6), ("Alfa".to_string(), 4)],
    };
    assert_eq!(formatear_resumen(&resumen), "TOTAL|10\nZeta|6\nAlfa|4");
}

#[test]
fn estado_como_texto_y_tipos() {
    let textos: [&'static str; 3] = [
        Estado::Emitida.como_texto(),
        Estado::Pagada.como_texto(),
        Estado::Anulada.como_texto(),
    ];
    assert_eq!(textos, ["emitida", "pagada", "anulada"]);
    let resultado: Result<Vec<Factura>, ErrorFactura> =
        cargar_facturas("F-1|2026-01-05|emitida|1|A");
    assert_eq!(resultado.map(|f| f.len()), Ok(1));
    let resumen: Resumen = resumir_facturas(&[]);
    let _: Vec<(String, u32)> = resumen.por_cliente;
    let texto: String = formatear_resumen(&resumen);
    assert_eq!(texto, "");
}

#[test]
fn no_panico_con_unicode() {
    let casos = [
        ("F-1|２０２６-01-05|emitida|1|A", ErrorFactura::Fecha { linea: 1 }),
        ("F-1|2026-01-05|emitida|１０|A", ErrorFactura::Importe { linea: 1 }),
        ("F-1|2026-01-05|émitida|1|A", ErrorFactura::Estado { linea: 1 }),
        ("F-1|2026-01-0é|emitida|1|A", ErrorFactura::Fecha { linea: 1 }),
    ];
    for (texto, esperado) in casos {
        assert_eq!(error_de(texto), esperado, "{texto}");
    }
    let facturas = cargar_facturas("ñ-1|2026-01-05|emitida|1|😀 ñ").expect("unicode válido");
    assert_eq!(facturas[0].numero, "ñ-1");
    assert_eq!(facturas[0].cliente, "😀 ñ");
}
