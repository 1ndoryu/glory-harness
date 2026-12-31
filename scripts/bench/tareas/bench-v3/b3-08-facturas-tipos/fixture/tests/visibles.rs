use facturas::{
    cargar_facturas, formatear_resumen, resumir_facturas, ErrorFactura, Estado, Factura, Resumen,
};

#[test]
fn carga_basica() {
    let facturas = cargar_facturas(
        "F-1|2026-01-05|emitida|12050|Acme\nF-2|2026-01-06|Pagada|5000|Acme\nF-3|2026-01-07|anulada|999|Otra",
    )
    .expect("texto válido");
    assert_eq!(facturas.len(), 3);
    assert_eq!(facturas[0], Factura {
        numero: "F-1".to_string(),
        fecha: "2026-01-05".to_string(),
        estado: Estado::Emitida,
        importe_centavos: 12050,
        cliente: "Acme".to_string(),
    });
    assert_eq!(facturas[1].estado, Estado::Pagada);
    assert_eq!(facturas[2].estado, Estado::Anulada);
    assert_eq!(facturas[2].estado.como_texto(), "anulada");
}

#[test]
fn resumen_suma_no_anuladas_y_ordena_clientes() {
    let facturas = cargar_facturas(
        "F-1|2026-01-05|emitida|100|Zeta\nF-2|2026-01-05|pagada|250|Alfa\nF-3|2026-01-05|anulada|999|Zeta\nF-4|2026-01-06|emitida|50|Alfa",
    )
    .expect("texto válido");
    assert_eq!(resumir_facturas(&facturas), Resumen {
        total_centavos: 400,
        por_cliente: vec![("Alfa".to_string(), 300), ("Zeta".to_string(), 100)],
    });
}

#[test]
fn formatea_resumen() {
    let resumen = Resumen {
        total_centavos: 400,
        por_cliente: vec![("Alfa".to_string(), 300), ("Zeta".to_string(), 100)],
    };
    assert_eq!(formatear_resumen(&resumen), "TOTAL|400\nAlfa|300\nZeta|100");
    let vacio = Resumen {
        total_centavos: 0,
        por_cliente: Vec::new(),
    };
    assert_eq!(formatear_resumen(&vacio), "");
}

#[test]
fn errores_de_campos_y_numero() {
    assert_eq!(
        cargar_facturas("F-1|2026-01-05|emitida|100"),
        Err(ErrorFactura::Campos { linea: 1 })
    );
    assert_eq!(
        cargar_facturas("  |2026-01-05|emitida|100|Acme"),
        Err(ErrorFactura::Numero { linea: 1 })
    );
}
