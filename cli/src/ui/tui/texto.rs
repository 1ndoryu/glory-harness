//! [059A-15 S2] Split mecánico de `tui.rs`: helpers de texto puro (byte_index/envolver_*). Movimiento puro — sin
//! cambios de lógica; el contenido se cortó por rangos del archivo original.
//!
use super::paleta::*;
use super::*;

pub(crate) fn byte_index(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Envuelve un texto plano en filas de ancho visual ≤ `ancho`, cortando en los
/// espacios (word wrap). Una palabra más ancha que `ancho` se parte por
/// caracteres para no desbordar. Devuelve filas sin espacios finales.
pub(crate) fn envolver_linea(texto: &str, ancho: usize) -> Vec<String> {
    let mut filas: Vec<String> = Vec::new();
    if ancho == 0 || texto.is_empty() {
        return filas;
    }
    let mut fila = String::new();
    let mut ancho_fila = 0usize;
    for token in texto.split_inclusive(' ') {
        // `split_inclusive` deja el espacio al final de cada token salvo el último.
        let (palabra, tiene_espacio) = match token.strip_suffix(' ') {
            Some(p) => (p, true),
            None => (token, false),
        };
        let ancho_palabra = UnicodeWidthStr::width(palabra);
        let ancho_token = ancho_palabra + usize::from(tiene_espacio);

        if ancho_fila + ancho_token <= ancho {
            fila.push_str(palabra);
            if tiene_espacio {
                fila.push(' ');
            }
            ancho_fila += ancho_token;
            continue;
        }

        // No cabe en la fila actual → cerrar la fila y empezar otra.
        if !fila.is_empty() {
            filas.push(fila.trim_end().to_string());
            fila.clear();
            ancho_fila = 0;
        }
        if ancho_palabra > ancho {
            // Palabra más ancha que la línea: partir por caracteres.
            filas.extend(partir_palabra(palabra, ancho));
        } else {
            fila.push_str(palabra);
            if tiene_espacio {
                fila.push(' ');
            }
            ancho_fila += ancho_token;
        }
    }
    if !fila.is_empty() {
        filas.push(fila.trim_end().to_string());
    }
    filas
}

/// Envuelve un texto con un prefijo en la primera fila y un colgante del mismo
/// ancho en las siguientes (indentado de párrafo). Útil para el cuerpo del
/// usuario y las tools.
#[cfg(test)]
pub(crate) fn envolver_con_prefijo(texto: &str, ancho: usize, prefijo: &str) -> Vec<String> {
    let ancho_prefijo = UnicodeWidthStr::width(prefijo);
    let ancho_util = ancho.saturating_sub(ancho_prefijo).max(1);
    let mut filas = envolver_linea(texto, ancho_util);
    if filas.is_empty() {
        return filas;
    }
    let relleno = " ".repeat(ancho_prefijo);
    for (i, fila) in filas.iter_mut().enumerate() {
        let indent = if i == 0 { prefijo } else { &relleno };
        *fila = format!("{indent}{fila}");
    }
    filas
}

/// Spans con estilo de una línea markdown (sin envolver todavía). Se envuelve
/// después para que `**negrita**` y `` `código` `` no se partan en el borde
/// de una fila y dejen marcadores literales.
pub(crate) fn render_markdown_spans(l: &str) -> Vec<Span<'static>> {
    if l.starts_with("```") {
        return vec![Span::styled(
            l.to_string(),
            Style::default().fg(info()),
        )];
    }

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut restante = l;
    while !restante.is_empty() {
        if let Some(pos) = restante.find("**") {
            restante = tramo_negrita(restante, pos, &mut spans);
        } else if let Some(pos) = restante.find('`') {
            restante = tramo_codigo(restante, pos, &mut spans);
        } else {
            spans.push(Span::raw(restante.to_string()));
            break;
        }
    }
    spans
}

/// Tramo `**negrita**` (o `**` literal si no cierra): empuja los spans y
/// devuelve el resto de la línea.
fn tramo_negrita<'a>(restante: &'a str, pos: usize, spans: &mut Vec<Span<'static>>) -> &'a str {
    let (antes, despues) = restante.split_at(pos);
    if !antes.is_empty() {
        spans.push(Span::raw(antes.to_string()));
    }
    let despues = &despues[2..];
    match despues.find("**") {
        Some(cierre) => {
            let (negrita, resto) = despues.split_at(cierre);
            spans.push(Span::styled(
                negrita.to_string(),
                Style::default()
                    .fg(primario())
                    .add_modifier(Modifier::BOLD),
            ));
            &resto[2..]
        }
        None => {
            spans.push(Span::raw("**".to_string()));
            despues
        }
    }
}

/// Tramo `` `código` `` (o backtick literal si no cierra): empuja los spans
/// y devuelve el resto de la línea.
fn tramo_codigo<'a>(restante: &'a str, pos: usize, spans: &mut Vec<Span<'static>>) -> &'a str {
    let (antes, despues) = restante.split_at(pos);
    if !antes.is_empty() {
        spans.push(Span::raw(antes.to_string()));
    }
    let despues = &despues[1..];
    match despues.find('`') {
        Some(cierre) => {
            let (codigo, resto) = despues.split_at(cierre);
            spans.push(Span::styled(
                codigo.to_string(),
                Style::default().fg(exito()),
            ));
            &resto[1..]
        }
        None => {
            spans.push(Span::raw("`".to_string()));
            despues
        }
    }
}

/// Recorta espacios finales de la última fila (pueden quedar en varios spans
/// si el estilo cambia justo antes del espacio).
fn recortar_final(fila: &mut Vec<Span<'static>>) {
    while let Some(ultimo) = fila.last_mut() {
        let recortado = ultimo.content.trim_end().to_string();
        if recortado.is_empty() {
            fila.pop();
        } else {
            if recortado.len() != ultimo.content.len() {
                ultimo.content = recortado.into();
            }
            break;
        }
    }
}

/// Cierra la fila actual recortando espacios finales y la añade a `filas`.
fn cerrar_fila(fila: &mut Vec<Span<'static>>, filas: &mut Vec<Line<'static>>) {
    recortar_final(fila);
    filas.push(Line::from(std::mem::take(fila)));
}

/// Parte una palabra más ancha que `ancho` en trozos de ancho visual ≤ `ancho`.
fn partir_palabra(palabra: &str, ancho: usize) -> Vec<String> {
    let mut trozos = Vec::new();
    let mut resto = palabra;
    while !resto.is_empty() {
        let mut trozo = String::new();
        let mut w = 0usize;
        for ch in resto.chars() {
            let cw = UnicodeWidthStr::width(ch.to_string().as_str());
            if w + cw > ancho {
                break;
            }
            trozo.push(ch);
            w += cw;
        }
        if trozo.is_empty() {
            // Carácter más ancho que la línea: evita bucle infinito.
            if let Some(ch) = resto.chars().next() {
                trozo.push(ch);
            }
        }
        let tam = trozo.len();
        trozos.push(trozo);
        resto = &resto[tam..];
    }
    trozos
}

/// Coloca una palabra (y su espacio final si cabe) en la fila actual,
/// cerrando filas cuando no cabe. `ancho_fila` se actualiza in-place.
fn empujar_palabra(
    fila: &mut Vec<Span<'static>>,
    filas: &mut Vec<Line<'static>>,
    ancho_fila: &mut usize,
    palabra: &str,
    tiene_espacio: bool,
    estilo: Style,
    ancho: usize,
) {
    let ancho_palabra = UnicodeWidthStr::width(palabra);
    let ancho_token = ancho_palabra + usize::from(tiene_espacio);
    if *ancho_fila + ancho_token <= ancho {
        if !palabra.is_empty() {
            fila.push(Span::styled(palabra.to_string(), estilo));
        }
        if tiene_espacio {
            fila.push(Span::styled(" ".to_string(), estilo));
        }
        *ancho_fila += ancho_token;
        return;
    }
    if !fila.is_empty() {
        cerrar_fila(fila, filas);
        *ancho_fila = 0;
    }
    if ancho_palabra > ancho {
        let trozos = partir_palabra(palabra, ancho);
        let total = trozos.len();
        for (i, trozo) in trozos.into_iter().enumerate() {
            let w = UnicodeWidthStr::width(trozo.as_str());
            fila.push(Span::styled(trozo, estilo));
            *ancho_fila = w.max(1);
            if i + 1 < total {
                cerrar_fila(fila, filas);
                *ancho_fila = 0;
            }
        }
        if tiene_espacio && *ancho_fila < ancho {
            fila.push(Span::styled(" ".to_string(), estilo));
            *ancho_fila += 1;
        }
        return;
    }
    if !palabra.is_empty() {
        fila.push(Span::styled(palabra.to_string(), estilo));
    }
    *ancho_fila = ancho_palabra;
    if tiene_espacio && *ancho_fila < ancho {
        fila.push(Span::styled(" ".to_string(), estilo));
        *ancho_fila += 1;
    }
}

/// Recorta `texto` a `ancho` columnas visuales añadiendo `…` al final si no
/// cabe (nunca parte un carácter por la mitad).
pub(crate) fn recortar_ancho(texto: &str, ancho: usize) -> String {
    if ancho == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(texto) <= ancho {
        return texto.to_string();
    }
    if ancho == 1 {
        return "…".to_string();
    }
    let mut salida = String::new();
    let mut usado = 0usize;
    for ch in texto.chars() {
        let cw = UnicodeWidthStr::width(ch.to_string().as_str());
        if usado + cw > ancho - 1 {
            break;
        }
        salida.push(ch);
        usado += cw;
    }
    salida.push('…');
    salida
}

/// Conserva el final de `texto` en `ancho` columnas con prefijo `…` (para
/// rutas largas: lo que importa es el último componente).
fn recortar_por_izquierda(texto: &str, ancho: usize) -> String {
    if ancho == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(texto) <= ancho {
        return texto.to_string();
    }
    if ancho == 1 {
        return "…".to_string();
    }
    let chars: Vec<char> = texto.chars().collect();
    let mut inicio = chars.len();
    let mut usado = 0usize;
    while inicio > 0 {
        let cw = UnicodeWidthStr::width(chars[inicio - 1].to_string().as_str());
        if usado + cw > ancho - 1 {
            break;
        }
        usado += cw;
        inicio -= 1;
    }
    let mut salida = String::from("…");
    salida.extend(&chars[inicio..]);
    salida
}

/// Acorta una ruta larga conservando sus últimos componentes:
/// `…\area-trabajo\glory-harness` (o `…/ws/glory-harness`).
pub(crate) fn acortar_ruta(ruta: &str, ancho: usize) -> String {
    if UnicodeWidthStr::width(ruta) <= ancho {
        return ruta.to_string();
    }
    let sep = if ruta.contains('\\') { '\\' } else { '/' };
    let partes: Vec<&str> = ruta.split(sep).filter(|p| !p.is_empty()).collect();
    let mut cola = String::new();
    for parte in partes.iter().rev() {
        let candidata = if cola.is_empty() {
            (*parte).to_string()
        } else {
            format!("{parte}{sep}{cola}")
        };
        let con_puntos = format!("…{sep}{candidata}");
        if UnicodeWidthStr::width(con_puntos.as_str()) <= ancho {
            cola = candidata;
        } else {
            break;
        }
    }
    if cola.is_empty() {
        return recortar_por_izquierda(ruta, ancho);
    }
    format!("…{sep}{cola}")
}

/// Cabecera visible de la TUI: `cabecera` recortada al ancho de la terminal
/// reservando sitio para `gh ` y para el indicador `  ▍` cuando el worker
/// está ocupado. Si la ruta del workspace no cabe, se conserva su final.
pub(crate) fn texto_cabecera(cabecera: &str, ancho: usize, ocupado: bool) -> String {
    let reserva = if ocupado { 3 } else { 0 };
    let util = ancho.saturating_sub(3 + reserva);
    acortar_cabecera(cabecera, util)
}

/// [V63] `cabecera` adaptada a `util` columnas (el espacio que dejan el logo,
/// el badge de modo, la rama git y el `%` de contexto): entera si cabe; si no,
/// acorta la ruta conservando su final; y si aún no cabe, recorta con `…`.
pub(crate) fn acortar_cabecera(cabecera: &str, util: usize) -> String {
    if UnicodeWidthStr::width(cabecera) <= util {
        return cabecera.to_string();
    }
    if let Some(pos) = cabecera.rfind(" · ") {
        let (prefijo, resto) = cabecera.split_at(pos);
        let ruta = &resto[3..];
        let ancho_ruta = util.saturating_sub(UnicodeWidthStr::width(prefijo) + 3);
        if ancho_ruta >= 8 {
            let candidata = format!("{prefijo} · {}", acortar_ruta(ruta, ancho_ruta));
            if UnicodeWidthStr::width(candidata.as_str()) <= util {
                return candidata;
            }
        }
    }
    recortar_ancho(cabecera, util)
}

/// Envuelve spans con estilo en filas de ancho visual ≤ `ancho`, cortando por
/// palabras y partiendo palabras más anchas que la línea. Mantiene el estilo
/// de cada tramo (negrita, código, color) a través del corte.
pub(crate) fn envolver_spans(spans: Vec<Span<'static>>, ancho: usize) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    if ancho == 0 {
        return filas;
    }
    let mut fila: Vec<Span<'static>> = Vec::new();
    let mut ancho_fila = 0usize;
    for span in spans {
        let estilo = span.style;
        let contenido = span.content.into_owned();
        for token in contenido.split_inclusive(' ') {
            let (palabra, tiene_espacio) = match token.strip_suffix(' ') {
                Some(p) => (p, true),
                None => (token, false),
            };
            empujar_palabra(
                &mut fila,
                &mut filas,
                &mut ancho_fila,
                palabra,
                tiene_espacio,
                estilo,
                ancho,
            );
        }
    }
    if !fila.is_empty() {
        cerrar_fila(&mut fila, &mut filas);
    }
    filas
}


/// [V75] Resumen compacto de un diff plegado con el conteo coloreado:
/// `↳ diff +A −R (Ctrl+D)` (verde lo agregado, rojo lo eliminado).
pub(crate) fn resumen_diff(diff: &str, sangria: &str) -> Line<'static> {
    let mut agregadas = 0usize;
    let mut eliminadas = 0usize;
    for linea in diff.lines() {
        if linea.starts_with("+++") || linea.starts_with("---") {
            continue;
        }
        if linea.starts_with('+') {
            agregadas += 1;
        } else if linea.starts_with('-') {
            eliminadas += 1;
        }
    }
    Line::from(vec![
        Span::styled(format!("{sangria}↳ diff "), Style::default().fg(tenue())),
        Span::styled(
            format!("+{agregadas}"),
            Style::default()
                .fg(diff_agregado())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled(
            format!("−{eliminadas}"),
            Style::default()
                .fg(diff_eliminado())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" (Ctrl+D)", Style::default().fg(tenue())),
    ])
}

/// [V75] Recorta una línea de spans al ancho visual dado sin partir UTF-8.
pub(crate) fn recortar_linea(linea: Line<'static>, ancho: usize) -> Line<'static> {
    let mut resto = ancho;
    let mut salida: Vec<Span<'static>> = Vec::new();
    for span in linea.spans {
        if resto == 0 {
            break;
        }
        let w = UnicodeWidthStr::width(span.content.as_ref());
        if w <= resto {
            resto -= w;
            salida.push(span);
        } else {
            let recorte = recortar_ancho(span.content.as_ref(), resto);
            if !recorte.is_empty() {
                salida.push(Span::styled(recorte, span.style));
            }
            break;
        }
    }
    Line::from(salida)
}
