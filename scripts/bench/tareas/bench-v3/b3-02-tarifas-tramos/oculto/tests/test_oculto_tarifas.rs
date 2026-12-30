use tarifas::{cargar_tramos, formatear_tramos, ErrorTarifa, Tramo};

fn tramo(zona: &str, original: &str, desde: u32, hasta: u32, precio: u32) -> Tramo {
    Tramo {
        zona: zona.to_string(),
        zona_original: original.to_string(),
        desde,
        hasta,
        precio_centavos: precio,
    }
}

#[test]
fn carga_omite_blancas_y_conserva_orden() {
    let texto = "  norte ,1,10,150\n\n   \nsur,1,5,0\nnorte,2,4,007";
    let tramos = cargar_tramos(texto).expect("texto válido");
    assert_eq!(tramos, vec![
        tramo("norte", "norte", 1, 10, 150),
        tramo("sur", "sur", 1, 5, 0),
        tramo("norte", "norte", 2, 4, 7),
    ]);
}

#[test]
fn normaliza_zona_y_conserva_original() {
    let tramos = cargar_tramos("  Norte   Alto ,1,4,50\nnorte alto,5,6,50").expect("texto válido");
    assert_eq!(tramos[0].zona, "norte alto");
    assert_eq!(tramos[0].zona_original, "Norte   Alto");
    assert_eq!(tramos[1].zona, "norte alto");
    assert_eq!(tramos[1].zona_original, "norte alto");
}

#[test]
fn vacio_y_solo_blancas() {
    assert_eq!(cargar_tramos(""), Ok(vec![]));
    assert_eq!(cargar_tramos("\n\n   \n"), Ok(vec![]));
}

#[test]
fn formato_invalido_es_linea_invalida() {
    let casos = [
        "norte,1,10",
        "norte,1,10,150,extra",
        ",1,10,150",
        "norte,,10,150",
        "norte,abc,10,150",
        "norte,-1,10,150",
        "norte,+1,10,150",
        "norte,1.5,10,150",
        "norte,1,10,",
        "norte,4294967296,10,150",
    ];
    for caso in casos {
        let resultado = cargar_tramos(caso);
        assert_eq!(resultado, Err(ErrorTarifa::LineaInvalida { numero: 1 }), "caso: {caso}");
    }
}

#[test]
fn numero_de_linea_cuenta_blancas() {
    let texto = "\n\nnorte,1,10,150\n\nsur,abc,5,100";
    assert_eq!(
        cargar_tramos(texto),
        Err(ErrorTarifa::LineaInvalida { numero: 5 })
    );
}

#[test]
fn rangos_invalidos_es_variante_exacta() {
    let casos = [
        "norte,0,10,150",
        "norte,5,5,150",
        "norte,6,5,150",
        "norte,1,10,100000001",
    ];
    for caso in casos {
        let resultado = cargar_tramos(caso);
        assert_eq!(resultado, Err(ErrorTarifa::RangoInvalido { numero: 1 }), "caso: {caso}");
    }
}

#[test]
fn limites_validos() {
    let tramos = cargar_tramos("norte,1,2,100000000\nsur,1,2,0").expect("texto válido");
    assert_eq!(tramos[0].precio_centavos, 100_000_000);
    assert_eq!(tramos[1].precio_centavos, 0);
}

#[test]
fn formato_con_salto_final_no_agrega_linea() {
    let tramos = cargar_tramos("norte,1,10,150\n").expect("texto válido");
    assert_eq!(tramos.len(), 1);
    assert_eq!(tramos[0].zona, "norte");
}

#[test]
fn formatear_vacio() {
    assert_eq!(formatear_tramos(&[]), "");
}

#[test]
fn formatear_ordena_y_usa_zona_normalizada() {
    let tramos = vec![
        tramo("sur", "Sur", 1, 5, 200),
        tramo("norte", "Norte", 2, 4, 50),
        tramo("norte", "  Norte ", 1, 10, 150),
    ];
    let esperado = "zona|desde|hasta|precio_centavos\nnorte|1|10|150\nnorte|2|4|50\nsur|1|5|200";
    let salida = formatear_tramos(&tramos);
    assert_eq!(salida, esperado);
    assert!(!salida.ends_with('\n'));
}

#[test]
fn ida_y_vuelta() {
    let texto = "sur,1,5,200\n  Norte   Alto ,1,10,150\nnorte alto,2,3,75";
    let tramos = cargar_tramos(texto).expect("texto válido");
    assert_eq!(
        formatear_tramos(&tramos),
        "zona|desde|hasta|precio_centavos\nnorte alto|1|10|150\nnorte alto|2|3|75\nsur|1|5|200"
    );
}
