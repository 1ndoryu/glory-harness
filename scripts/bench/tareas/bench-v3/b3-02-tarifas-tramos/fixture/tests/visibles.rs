use tarifas::{cargar_tramos, formatear_tramos, Tramo};

#[test]
fn carga_basica() {
    let tramos = cargar_tramos("norte,1,10,150\nsur,1,5,200").expect("texto válido");
    assert_eq!(tramos.len(), 2);
    assert_eq!(tramos[0].zona, "norte");
    assert_eq!(tramos[1].precio_centavos, 200);
}

#[test]
fn normaliza_zona_y_conserva_original() {
    let tramos = cargar_tramos("  Norte   Alto ,1,4,50").expect("texto válido");
    assert_eq!(tramos, vec![Tramo {
        zona: "norte alto".to_string(),
        zona_original: "Norte   Alto".to_string(),
        desde: 1,
        hasta: 4,
        precio_centavos: 50,
    }]);
}

#[test]
fn formatea_ordenado() {
    let tramos = cargar_tramos("sur,1,5,200\nnorte,1,10,150").expect("texto válido");
    assert_eq!(
        formatear_tramos(&tramos),
        "zona|desde|hasta|precio_centavos\nnorte|1|10|150\nsur|1|5|200"
    );
}
