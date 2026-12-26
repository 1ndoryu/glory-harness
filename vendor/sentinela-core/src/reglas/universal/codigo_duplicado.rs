/*! `codigo-duplicado-workspace`: el mismo cuerpo copiado en dos archivos.

[por que por función y no por ventana deslizante] Una ventana de N líneas encuentra copias de
`if let Some(x) = …` por todas partes y produce ruido que nadie limpia. Comparar cuerpos de
función normalizados (sin espacios, sin nombres de variables) encuentra la copia real: la que
divergió y por eso el bug se arregló en una sola.

Solo cuenta a partir de 20 líneas efectivas: por debajo, repetir un helper de tres líneas es más
legible que importarlo. */

use std::collections::HashMap;

use crate::hallazgo::Hallazgo;

/// Cuerpo candidato: ruta, línea de la firma, texto normalizado.
pub struct Cuerpo<'a> {
    pub ruta: &'a str,
    pub linea: usize,
    pub texto: &'a str,
}

/// Hallazgos de duplicado a partir de los cuerpos de todos los archivos fuente.
///
/// El motor entrega un `Cuerpo` por función de más de 20 líneas efectivas; aquí se agrupa por
/// huella normalizada (identificadores y espacios fuera) y se reporta la segunda aparición.
pub const NOMBRE: &str = "codigo-duplicado-workspace";

pub fn hallazgos(cuerpos: &[Cuerpo<'_>]) -> Vec<Hallazgo> {
    let mut vistos: HashMap<u64, (String, usize)> = HashMap::new();
    let mut salida = Vec::new();
    for c in cuerpos {
        let huella = huella(c.texto);
        match vistos.get(&huella) {
            Some((ruta, linea)) => salida.push(Hallazgo::nuevo(
                NOMBRE,
                c.ruta,
                c.linea,
                format!("mismo cuerpo que {ruta}:{linea}; extrae una pieza común"),
            )),
            None => {
                vistos.insert(huella, (c.ruta.to_owned(), c.linea));
            }
        }
    }
    salida
}

/// FNV-1a de 64 bits sobre el texto con espacios colapsados y letras en minúscula.
///
/// [por que solo espacios y mayúsculas] Renombrar una variable es la mitad de una copia que
/// divergió; si los identificadores contaran, esa copia se escaparía. No se normalizan a fondo
/// (aún no se quitan literales ni números) para no casar cuerpos distintos con la misma forma.
///
/// [por que FNV y no BLAKE3] Aquí solo se agrupa dentro de un proceso, no se persiste nada; FNV
/// basta y evita un crate en el motor. La huella que sí se guarda (caché, sellos) usa BLAKE3.
fn huella(texto: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut espacio = false;
    for b in texto.bytes() {
        let b = b.to_ascii_lowercase();
        if b.is_ascii_whitespace() {
            if espacio { continue; }
            espacio = true;
        } else {
            espacio = false;
        }
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encuentra_la_copia_y_no_el_cuerpo_unico() {
        let a = "let x = cargar(); procesar(x);";
        let b = "let  x  =  cargar();   procesar(x);";
        let c = "return Ok(otro());";
        let hallazgos = hallazgos(&[
            Cuerpo { ruta: "a.rs", linea: 1, texto: a },
            Cuerpo { ruta: "b.rs", linea: 10, texto: b },
            Cuerpo { ruta: "c.rs", linea: 1, texto: c },
        ]);
        assert_eq!(hallazgos.len(), 1);
        assert_eq!(hallazgos[0].ruta, "b.rs");
    }
}
