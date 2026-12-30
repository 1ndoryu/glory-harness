//! [V69] Compresión de salidas largas de `comando`: cabeza + cola + errores reales.
//!
//! El corte anterior se quedaba con los primeros 8 KB y tiraba el final, que es donde los tests
//! y los compiladores dicen qué falló; el agente re-ejecutaba con `tail`/`grep` y pagaba otra
//! llamada. Aquí se conserva la cabecera, el final y las líneas de error del tramo omitido,
//! todo dentro de un tope de bytes. Es pura: la usan el runner del CLI (tope de 8 KB) y la tool
//! `comando` del núcleo (tope de 4 KB para lo que ve el modelo).

use std::collections::HashSet;

/// Tope de la salida de `comando` que ve el modelo (4 KB ≈ 1 000 tokens).
pub const TOPE_SALIDA_AGENTE: usize = 4 * 1024;

/// Largo máximo de una línea de error rescatada del tramo omitido.
const TOPE_LINEA_ERROR: usize = 240;

/// Marcas de fallo de compiladores, tests y runners (sin depender de un formato concreto).
const MARCAS_ERROR: &[&str] = &[
    "error",
    "traceback",
    "failed",
    "failure",
    "exception",
    "panicked",
    "assert",
    "fatal",
    "fallo",
    "falla",
    "no such file",
    "not found",
    "cannot",
    "errno",
    "✗",
    "×",
];

/// Devuelve la salida comprimida y si hubo corte. Si cabe en `tope` no se toca.
pub fn comprimir_salida(salida: &str, tope: usize) -> (String, bool) {
    if salida.len() <= tope {
        return (salida.to_owned(), false);
    }
    let lineas: Vec<&str> = salida.split('\n').collect();
    let (cabecera, i_cab) = cabecera_de(&lineas, tope / 4);
    let (cola, j_cola) = cola_de(&lineas, i_cab, tope / 2);
    let usados = suma_bytes(&cabecera) + suma_bytes(&cola);
    let errores = errores_del_tramo(&lineas[i_cab..j_cola], tope.saturating_sub(usados + 160));
    let omitidas = j_cola.saturating_sub(i_cab);
    let mut salida_final = String::new();
    for linea in &cabecera {
        salida_final.push_str(linea);
        salida_final.push('\n');
    }
    salida_final.push_str(&format!("…(salida truncada: {omitidas} líneas omitidas)\n"));
    if !errores.is_empty() {
        salida_final.push_str("…(errores del tramo omitido)\n");
        for linea in &errores {
            salida_final.push_str(linea);
            salida_final.push('\n');
        }
    }
    salida_final.push_str("…(últimas líneas)\n");
    for linea in &cola {
        salida_final.push_str(linea);
        salida_final.push('\n');
    }
    (salida_final, true)
}

/// Primeras líneas que caben en `presupuesto`; si la primera no cabe, se recorta.
fn cabecera_de<'a>(lineas: &[&'a str], presupuesto: usize) -> (Vec<String>, usize) {
    let mut salida: Vec<String> = Vec::new();
    let mut usados = 0usize;
    let mut i = 0usize;
    while i < lineas.len() {
        let costo = lineas[i].len() + 1;
        if usados + costo > presupuesto {
            if salida.is_empty() {
                salida.push(recortar(lineas[i], presupuesto.saturating_sub(2)));
            }
            break;
        }
        usados += costo;
        salida.push(lineas[i].to_owned());
        i += 1;
    }
    (salida, i)
}

/// Últimas líneas que caben en `presupuesto` sin bajar de `minimo`; si la última no cabe, se recorta.
fn cola_de<'a>(lineas: &[&'a str], minimo: usize, presupuesto: usize) -> (Vec<String>, usize) {
    let mut salida: Vec<String> = Vec::new();
    let mut usados = 0usize;
    let mut j = lineas.len();
    while j > minimo {
        let costo = lineas[j - 1].len() + 1;
        if usados + costo > presupuesto {
            if salida.is_empty() {
                salida.push(recortar(lineas[j - 1], presupuesto.saturating_sub(2)));
                j -= 1;
            }
            break;
        }
        usados += costo;
        j -= 1;
        salida.push(lineas[j].to_owned());
    }
    salida.reverse();
    (salida, j)
}

/// Líneas de error del tramo omitido, sin duplicados y dentro de `presupuesto`.
fn errores_del_tramo(tramo: &[&str], presupuesto: usize) -> Vec<String> {
    let mut salida: Vec<String> = Vec::new();
    let mut vistos: HashSet<String> = HashSet::new();
    let mut usados = 0usize;
    for linea in tramo {
        if !es_linea_de_error(linea) {
            continue;
        }
        let recorte = recortar(linea.trim_end(), TOPE_LINEA_ERROR);
        if !vistos.insert(recorte.clone()) {
            continue;
        }
        let costo = recorte.len() + 1;
        if usados + costo > presupuesto {
            break;
        }
        usados += costo;
        salida.push(recorte);
    }
    salida
}

/// ¿La línea parece un fallo real? Los resúmenes en cero («0 errors») no cuentan.
fn es_linea_de_error(linea: &str) -> bool {
    let l = linea.to_ascii_lowercase();
    const EN_CERO: &[&str] = &["0 error", "0 failed", "0 failure", "errors=0", "failures=0", "errores=0"];
    if EN_CERO.iter().any(|m| l.contains(m)) {
        return false;
    }
    MARCAS_ERROR.iter().any(|m| l.contains(m))
}

/// Recorta a `max_bytes` respetando borde de carácter; `…` final si cortó.
fn recortar(texto: &str, max_bytes: usize) -> String {
    if texto.len() <= max_bytes {
        return texto.to_owned();
    }
    let mut fin = max_bytes;
    while fin > 0 && !texto.is_char_boundary(fin) {
        fin -= 1;
    }
    format!("{}…", &texto[..fin])
}

fn suma_bytes(lineas: &[String]) -> usize {
    lineas.iter().map(|l| l.len() + 1).sum()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn v69_salida_corta_no_se_toca() {
        let texto = "código de salida: 0\nhola\n";
        let (salida, cortada) = comprimir_salida(texto, TOPE_SALIDA_AGENTE);
        assert!(!cortada);
        assert_eq!(salida, texto);
    }

    #[test]
    fn v69_salida_larga_conserva_cabeza_cola_y_errores() {
        let mut texto = String::from("inicio: compilando\n");
        for i in 0..400 {
            texto.push_str(&format!("linea de ruido {i} que no dice nada\n"));
        }
        texto.push_str("error[E0308]: tipos incompatibles en src/a.rs\n");
        for i in 400..800 {
            texto.push_str(&format!("más ruido {i}\n"));
        }
        texto.push_str("FAILED (failures=1)\n");
        let (salida, cortada) = comprimir_salida(&texto, TOPE_SALIDA_AGENTE);
        assert!(cortada);
        assert!(salida.len() <= TOPE_SALIDA_AGENTE, "largo: {}", salida.len());
        assert!(salida.starts_with("inicio: compilando"), "{}", &salida[..80]);
        assert!(salida.contains("error[E0308]"), "falta el error del tramo");
        assert!(salida.contains("FAILED (failures=1)"), "falta la cola");
        assert!(salida.contains("salida truncada"), "falta el marcador");
    }

    #[test]
    fn v69_resumenes_en_cero_no_cuentan_como_error() {
        assert!(!es_linea_de_error("Ran 9 tests in 0.01s"));
        assert!(!es_linea_de_error("OK (errors=0, failures=0)"));
        assert!(!es_linea_de_error("0 errors found"));
        assert!(es_linea_de_error("error[E0425]: no encontrado"));
        assert!(es_linea_de_error("FAILED (failures=1)"));
    }

    #[test]
    fn v69_linea_unica_gigante_se_recorta_sin_vaciarse() {
        let texto = "x".repeat(50_000);
        let (salida, cortada) = comprimir_salida(&texto, TOPE_SALIDA_AGENTE);
        assert!(cortada);
        assert!(salida.len() <= TOPE_SALIDA_AGENTE, "largo: {}", salida.len());
        assert!(salida.contains("xxxx"), "sin contenido: {}", &salida[..40.min(salida.len())]);
    }
}
