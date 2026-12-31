use almacen::{cargar_existencias, formatear_existencias, listar_reposicion, Existencia};

#[test]
fn carga_basica() {
    let existencias = cargar_existencias("ab-1;pasillo norte;10;4\nCD-2;Pasillo Sur;2;5")
        .expect("texto válido");
    assert_eq!(existencias.len(), 2);
    assert_eq!(existencias[0], Existencia {
        codigo: "AB-1".to_string(),
        codigo_original: "ab-1".to_string(),
        pasillo: "pasillo norte".to_string(),
        cantidad: 10,
        minimo: 4,
    });
    assert_eq!(existencias[1].codigo, "CD-2");
}

#[test]
fn normaliza_pasillo() {
    let existencias = cargar_existencias("x1;  Pasillo   Norte ;1;1").expect("texto válido");
    assert_eq!(existencias[0].pasillo, "pasillo norte");
}

#[test]
fn formatea_ordenado() {
    let existencias = cargar_existencias("cd-2;sur;2;5\nab-1;norte;10;4").expect("texto válido");
    assert_eq!(
        formatear_existencias(&existencias),
        "codigo|pasillo|cantidad|minimo\nAB-1|norte|10|4\nCD-2|sur|2|5"
    );
}

#[test]
fn reposicion_ordenada() {
    let existencias = cargar_existencias("ab-1;norte;1;5\ncd-2;sur;0;10\nzz-9;sur;9;9")
        .expect("texto válido");
    assert_eq!(
        listar_reposicion(&existencias),
        vec!["CD-2".to_string(), "AB-1".to_string()]
    );
}
