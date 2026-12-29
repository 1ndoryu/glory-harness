//! Helpers de la entrada multilínea de la TUI: filas visuales con corte duro
//! por ancho (como un textarea), posición del cursor dentro de ellas y
//! movimiento vertical/inicio-fin de línea. Separado de `texto.rs` para
//! mantener ambos módulos bajo el tope de líneas efectivas.

use super::*;
use unicode_width::UnicodeWidthChar;

/// Filas visuales de la entrada multilínea: parte por `\n` y envuelve cada
/// línea lógica por ancho visual con corte duro. Devuelve `(texto,
/// inicio_en_chars)` por fila; una línea vacía produce una fila vacía y una
/// fila llena al final deja una fila vacía extra para que el cursor tras el
/// último carácter tenga dónde pintarse.
pub(crate) fn filas_de_entrada(entrada: &str, ancho: usize) -> Vec<(String, usize)> {
    let ancho = ancho.max(1);
    let mut filas: Vec<(String, usize)> = Vec::new();
    let mut inicio_linea = 0usize;
    for linea in entrada.split('\n') {
        envolver_entrada(linea, inicio_linea, ancho, &mut filas);
        inicio_linea += linea.chars().count() + 1;
    }
    if let Some((ultima, inicio)) = filas.last() {
        if UnicodeWidthStr::width(ultima.as_str()) >= ancho {
            let fin = inicio + ultima.chars().count();
            filas.push((String::new(), fin));
        }
    }
    filas
}

/// Añade a `filas` las filas visuales de UNA línea lógica de la entrada
/// (corte duro por ancho visual); una línea vacía añade una fila vacía.
fn envolver_entrada(
    linea: &str,
    inicio_linea: usize,
    ancho: usize,
    filas: &mut Vec<(String, usize)>,
) {
    if linea.is_empty() {
        filas.push((String::new(), inicio_linea));
        return;
    }
    let mut fila = String::new();
    let mut ancho_fila = 0usize;
    let mut inicio_fila = inicio_linea;
    for c in linea.chars() {
        let w = c.width().unwrap_or(0);
        if ancho_fila + w > ancho && !fila.is_empty() {
            let n = fila.chars().count();
            filas.push((std::mem::take(&mut fila), inicio_fila));
            inicio_fila += n;
            ancho_fila = 0;
        }
        fila.push(c);
        ancho_fila += w;
    }
    if !fila.is_empty() {
        filas.push((fila, inicio_fila));
    }
}

/// Posición `(fila, columna)` del cursor (índice de chars) dentro de las
/// filas de `filas_de_entrada`. La columna es ancho visual.
pub(crate) fn cursor_en_filas(filas: &[(String, usize)], cursor: usize) -> (usize, usize) {
    for (i, (texto, inicio)) in filas.iter().enumerate() {
        let fin = inicio + texto.chars().count();
        if cursor < fin {
            return (i, columna_en(texto, cursor.saturating_sub(*inicio)));
        }
        if cursor > fin {
            continue;
        }
        // cursor == fin: si la fila siguiente continúa esta (sin `\n` de por
        // medio) el cursor va al inicio de la continuación; si no, al final.
        let continua = filas.get(i + 1).is_some_and(|(_, sig)| *sig == fin);
        if continua {
            return (i + 1, 0);
        }
        return (i, UnicodeWidthStr::width(texto.as_str()));
    }
    let i = filas.len().saturating_sub(1);
    let texto = filas.get(i).map(|(t, _)| t.as_str()).unwrap_or("");
    (i, UnicodeWidthStr::width(texto))
}

/// Ancho visual de los primeros `chars` caracteres de `texto`.
fn columna_en(texto: &str, chars: usize) -> usize {
    let antes: String = texto.chars().take(chars).collect();
    UnicodeWidthStr::width(antes.as_str())
}

/// Mueve el cursor `delta` filas visuales (arriba negativo, abajo positivo)
/// conservando la columna (acotada al ancho de la fila destino). `None` si no
/// hay fila en esa dirección.
pub(crate) fn mover_cursor_fila(
    entrada: &str,
    cursor: usize,
    ancho: usize,
    delta: isize,
) -> Option<usize> {
    let filas = filas_de_entrada(entrada, ancho);
    let (fila, col) = cursor_en_filas(&filas, cursor);
    let destino = fila as isize + delta;
    if destino < 0 || destino as usize >= filas.len() {
        return None;
    }
    let (texto, inicio) = &filas[destino as usize];
    let mut w = 0usize;
    let mut n = 0usize;
    for c in texto.chars() {
        let cw = c.width().unwrap_or(0);
        if w + cw > col {
            break;
        }
        w += cw;
        n += 1;
    }
    Some(inicio + n)
}

/// Inicio (índice de chars) de la línea lógica que contiene el cursor.
pub(crate) fn inicio_de_linea(entrada: &str, cursor: usize) -> usize {
    let mut inicio = 0usize;
    for (i, c) in entrada.chars().enumerate() {
        if i >= cursor {
            break;
        }
        if c == '\n' {
            inicio = i + 1;
        }
    }
    inicio
}

/// Fin (índice de chars, antes del `\n`) de la línea lógica que contiene el
/// cursor.
pub(crate) fn fin_de_linea(entrada: &str, cursor: usize) -> usize {
    let mut i = 0usize;
    for c in entrada.chars() {
        if i >= cursor && c == '\n' {
            return i;
        }
        i += 1;
    }
    i
}
