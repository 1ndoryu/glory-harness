    use super::*;

    /// Un índice con un solo archivo, como lo sumaría el motor.
    fn con_uno(ruta: &str, lenguaje: Lenguaje, texto: &str) -> Indice {
        let mut i = Indice::default();
        i.sumar(ruta, &Vista::nueva(lenguaje, texto.to_owned()));
        i
    }

    #[test]
    fn indexa_tokens_css_y_runtime() {
        let mut i = con_uno("a.css", Lenguaje::Css, ":root {
  --color: #fff;
}
");
        i.sumar("b.tsx", &Vista::nueva(Lenguaje::Ts, "el.style.setProperty('--alto', '2px');
".to_owned()));
        assert!(i.declarado("--color"));
        assert!(i.declarado("--alto"));
        assert!(!i.declarado("--inventado"));
    }

    #[test]
    fn los_comentarios_no_declaran_tokens_ni_clases() {
        let i = con_uno("a.css", Lenguaje::Css, "/* --viejo: 1px; */
.btn { color: red; }
");
        assert!(!i.declarado("--viejo"));
        assert_eq!(i.clases.len(), 1);
    }

    #[test]
    fn la_supresion_vale_para_la_linea_siguiente() {
        let i = con_uno("a.css", Lenguaje::Css,
            "/* sentinela-ok(css-var-indefinida): heredado del tema viejo, se migra en S9 */
.a { color: var(--x); }
");
        assert!(i.suprimida("a.css", "css-var-indefinida", 2));
        assert!(!i.suprimida("a.css", "css-clase-huerfana", 2));
    }

    /// La clase pasada por un ayudante (`clsx`, `createElement`) cuenta como uso.
    #[test]
    fn los_ayudantes_de_clases_cuentan_como_consumo() {
        let i = con_uno("a.tsx", Lenguaje::Ts,
            "const c = clsx('tarjeta', activa && 'activa');\nconst e = createElement('main', 'contenidoEditor');\nconst t = el('div', 'toast-mensaje');\n");
        assert!(i.usadas.contains("tarjeta"));
        assert!(i.usadas.contains("activa"), "las cadenas del ayudante cuentan: {:?}", i.usadas);
        assert!(i.usadas.contains("contenidoEditor"));
        assert!(i.usadas.contains("toast-mensaje"), "la fábrica `el` también: {:?}", i.usadas);
        // Una cadena que no es una lista de clases (lleva dos puntos y espacios de más) no cuenta.
        let j = con_uno("b.tsx", Lenguaje::Ts, "const x = label('no es clase: x');\n");
        assert!(!j.usadas.contains("no"), "{:?}", j.usadas);
        assert!(!j.usadas.contains("clase:"));
    }

    /// Las claves de un objeto de estilo abierto en varias líneas declaran sus tokens.
    #[test]
    fn las_claves_de_estilo_multilinea_declaran_tokens() {
        let i = con_uno("a.tsx", Lenguaje::Ts,
            "<div style={{\n  '--ventanaX': `${x}px`,\n  '--ventanaY': `${y}px`,\n}} />\n");
        assert!(i.declarado("--ventanaY"), "{:?}", i.tokens.keys().collect::<Vec<_>>());
    }

    /// Una función `claseEstado(…)` devuelve nombres de clase: su cuerpo es un portador.
    #[test]
    fn la_funcion_que_devuelve_clases_es_portadora() {
        let i = con_uno("a.ts", Lenguaje::Ts,
            "export function claseEstado(s: string): string {\n    if (s === 'vivo') return 'vpsEstado vpsEstado--ok';\n    return 'vpsEstado';\n}\n");
        assert!(i.usadas.contains("vpsEstado--ok"), "{:?}", i.usadas);
    }

    /// Una clase que se arma con plantilla (`toastAccionBtn${v}`) se reconoce por su prefijo.
    #[test]
    fn el_prefijo_de_plantilla_marca_la_clase_como_usada() {
        let i = con_uno("a.tsx", Lenguaje::Ts,
            "<b className={`toastAccionBtn toastAccionBtn${variante}`} />\n");
        assert_eq!(i.prefijos.iter().map(String::as_str).collect::<Vec<_>>(), vec!["toastAccionBtn"]);
        assert!(crate::reglas::css::clase_huerfana::usada(&i, "toastAccionBtnPeligro"));
        assert!(!crate::reglas::css::clase_huerfana::usada(&i, "toastOtra"),
            "otro nombre con el mismo comienzo no se usa");
    }

    /// Una clase buscada con `closest('.fila, …')` cuenta como uso.
    #[test]
    fn la_clase_en_closest_cuenta_como_uso() {
        let i = con_uno("a.ts", Lenguaje::Ts,
            "if ((e.target as HTMLElement).closest('.fila, [role=\"menu\"]')) return;\n");
        assert!(i.usadas.contains("fila"), "{:?}", i.usadas);
    }

    /// Un mapa de tamaños también transporta clases.
    #[test]
    fn el_mapa_de_tamanos_transporta_clases() {
        let i = con_uno("a.tsx", Lenguaje::Ts,
            "const mapaTamano: Record<T, string> = {\n    '2xl': 'avatar2xl',\n};\n");
        assert!(i.usadas.contains("avatar2xl"), "{:?}", i.usadas);
    }

    #[test]
    fn set_property_no_es_estilo_en_linea() {
        let i = con_uno("a.ts", Lenguaje::Ts,
            "el.style.setProperty('--alto', '2px');
el.style.color = 'red';
");
        assert_eq!(i.inline.len(), 1);
    }

    #[test]
    fn un_estilo_que_solo_declara_tokens_no_es_estilo_en_linea() {
        let i = con_uno("a.tsx", Lenguaje::Ts,
            "<A style={{ '--alto': `${h}px` }} />\n<B style={{\n  color: 'red',\n}} />\n");
        assert_eq!(i.inline.len(), 1, "el primero solo declara un token; el segundo pinta un color");
        assert_eq!(i.tokens.get("--alto").map(Vec::len), Some(1));
    }

/// `!important` no cambia el valor: `inherit !important` es la palabra clave `inherit`.
#[test]
fn el_important_no_cambia_el_valor() {
    let i = con_uno("a.css", Lenguaje::Css, ".a {\n    font-size: inherit !important;\n}\n");
    assert_eq!(i.valores.len(), 1);
    assert_eq!(i.valores[0].valor, "inherit");
}

/// Un selector con pseudoclase no es una declaración `color: focus-visible`.
#[test]
fn el_selector_con_pseudoclase_no_es_declaracion() {
    let i = con_uno("a.css", Lenguaje::Css,
        ".paleta__color:focus-visible {\n    color: var(--tinta);\n}\n");
    assert_eq!(i.valores.len(), 1, "{:?}", i.valores.iter().map(|v| (&v.propiedad, &v.valor)).collect::<Vec<_>>());
    assert_eq!(i.valores[0].propiedad, "color");
    assert_eq!(i.valores[0].valor, "var(--tinta)");
}
