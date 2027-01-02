//! Bloques visuales de la conversación (usuario, asistente, razonamiento,
//! tools, diff y bienvenida). Separado de `render.rs` para mantener el
//! layout y la caché de filas bajo el tope de líneas efectivas; el panel
//! lateral con pestañas vive en `panel.rs`.

use super::detalle::{self, DetalleNivel};
use super::paleta::*;
use super::texto::*;
use super::*;

/// Tope de líneas de diff que se pintan por tool (el resto se resume).
const MAX_DIFF_LINEAS: usize = 60;

/// Genera las filas visuales pre-envueltas de UN bloque. `cursor` pinta el
/// indicador ▍ en la cabecera del asistente (bloque en streaming).
/// `razonamiento_visible` y `diffs_visibles` son los plegados de V71
/// (`Ctrl+R` y `Ctrl+D`); `detalle` es el nivel de V109 (`/detalle`, `Ctrl+E`).
pub(crate) fn filas_de_bloque(
    msg: &Bloque,
    ancho: usize,
    cursor: bool,
    razonamiento_visible: bool,
    diffs_visibles: bool,
    detalle: DetalleNivel,
) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    match msg.rol {
        Rol::Usuario => {
            filas.push(Line::from(vec![
                Span::styled("▌ ", Style::default().fg(primario()).bg(panel())),
                Span::styled(
                    "tú",
                    Style::default()
                        .fg(primario())
                        .bg(panel())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(tenue()).bg(panel())),
            ]));
            filas.extend(filas_de_usuario(&msg.cuerpo, ancho));
        }
        Rol::Asistente => {
            let mut cabecera = vec![
                Span::styled(
                    "asistente",
                    Style::default()
                        .fg(exito())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(tenue())),
            ];
            if cursor {
                cabecera.push(Span::styled(
                    " ▍",
                    Style::default()
                        .fg(exito())
                        .add_modifier(Modifier::BOLD),
                ));
            }
            filas.push(Line::from(cabecera));
            filas.extend(filas_de_razonamiento(
                &msg.razonamiento,
                ancho,
                razonamiento_visible,
            ));
            filas.extend(filas_de_asistente(&msg.cuerpo, ancho));
            filas.extend(filas_de_tools(&msg.tools, ancho, diffs_visibles, detalle));
        }
        Rol::Aviso => {
            filas.push(Line::from(vec![
                Span::styled("· ", Style::default().fg(info())),
                Span::styled(
                    "aviso",
                    Style::default().fg(info()).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(tenue())),
            ]));
            filas.extend(filas_de_texto(&msg.cuerpo, ancho, tenue()));
        }
        Rol::Error => {
            filas.push(Line::from(vec![
                Span::styled(
                    "✗ ",
                    Style::default().fg(error()).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    "error",
                    Style::default().fg(error()).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ·", Style::default().fg(tenue())),
            ]));
            filas.extend(filas_de_texto(&msg.cuerpo, ancho, error()));
        }
    }
    filas
}

/// [V71] Filas del razonamiento del asistente: plegado a una línea con el
/// número de líneas (`Ctrl+R` lo despliega) o desplegado en tenue itálica con
/// prefijo `┊`.
fn filas_de_razonamiento(texto: &str, ancho: usize, visible: bool) -> Vec<Line<'static>> {
    let texto = texto.trim();
    if texto.is_empty() {
        return Vec::new();
    }
    let lineas = texto.lines().count();
    if !visible {
        let resumen = format!("  ↳ razonamiento · {lineas} líneas (Ctrl+R)");
        return vec![Line::from(Span::styled(
            recortar_ancho(&resumen, ancho),
            Style::default().fg(tenue()),
        ))];
    }
    let mut filas = vec![Line::from(Span::styled(
        recortar_ancho(
            &format!("  ↳ razonamiento (Ctrl+R) · {lineas} líneas"),
            ancho,
        ),
        Style::default().fg(info()),
    ))];
    let ancho_util = ancho.saturating_sub(4).max(1);
    let estilo = Style::default().fg(tenue()).add_modifier(Modifier::ITALIC);
    for linea in texto.lines() {
        if linea.trim().is_empty() {
            continue;
        }
        for fila in envolver_linea(linea, ancho_util) {
            filas.push(Line::from(vec![
                Span::styled("  ┊ ", Style::default().fg(tenue())),
                Span::styled(fila, estilo),
            ]));
        }
    }
    filas
}

/// Filas de un bloque de texto del sistema (aviso o error): texto envuelto al
/// ancho útil con sangría de 2 columnas y el color del bloque.
fn filas_de_texto(cuerpo: &str, ancho: usize, color: Color) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        for fila in envolver_linea(linea_logica, ancho_util) {
            filas.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(fila, Style::default().fg(color)),
            ]));
        }
    }
    filas
}

/// Filas del cuerpo del usuario: barra izquierda `▌` en color primario,
/// fondo de panel y texto envuelto al ancho útil.
fn filas_de_usuario(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::from(Span::styled(
                "▌",
                Style::default().fg(primario()).bg(panel()),
            )));
            continue;
        }
        for fila in envolver_linea(linea_logica, ancho_util) {
            filas.push(Line::from(vec![
                Span::styled("▌ ", Style::default().fg(primario()).bg(panel())),
                Span::styled(fila, Style::default().fg(texto()).bg(panel())),
            ]));
        }
    }
    filas
}

/// Filas del cuerpo del asistente: markdown ligero línea a línea, envuelto
/// por spans para conservar negrita/código, con sangría de 2 columnas.
fn filas_de_asistente(cuerpo: &str, ancho: usize) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let ancho_util = ancho.saturating_sub(2).max(1);
    for linea_logica in cuerpo.lines() {
        if linea_logica.is_empty() {
            filas.push(Line::default());
            continue;
        }
        let spans = render_markdown_spans(linea_logica);
        for fila in envolver_spans(spans, ancho_util) {
            let mut spans = vec![Span::raw("  ")];
            spans.extend(fila.spans);
            filas.push(Line::from(spans));
        }
    }
    filas
}

/// Prefijo de la primera fila y sangría de continuación de una tool: `  ` y
/// `    ` suelta, o `  │ ` y `  │   ` dentro de una tarjeta agrupada (>1).
pub(crate) fn prefijos_tool(agrupada: bool) -> (&'static str, &'static str) {
    if agrupada {
        ("  │ ", "  │   ")
    } else {
        ("  ", "    ")
    }
}

/// Fila de una tool: primera con `prefijo icono `, continuaciones con la
/// sangría para alinear el texto en la misma columna.
fn fila_tool(
    icono: &Span<'static>,
    color: Color,
    fila: String,
    primera: bool,
    agrupada: bool,
) -> Line<'static> {
    let (prefijo, sangria) = prefijos_tool(agrupada);
    if primera {
        Line::from(vec![
            Span::raw(prefijo),
            icono.clone(),
            Span::raw(" "),
            Span::styled(fila, Style::default().fg(color)),
        ])
    } else {
        Line::from(vec![
            Span::raw(sangria),
            Span::styled(fila, Style::default().fg(color)),
        ])
    }
}

/// [V71] Cabecera de la tarjeta de tools agrupadas (`┌ herramientas · N` con
/// el conteo por estado).
fn fila_grupo_tools(tools: &[ToolLinea], ancho: usize) -> Line<'static> {
    let ok = tools.iter().filter(|t| t.estado == ToolEstado::Ok).count();
    let err = tools
        .iter()
        .filter(|t| t.estado == ToolEstado::Error)
        .count();
    let curso = tools.len() - ok - err;
    let mut texto = format!("  ┌ herramientas · {}", tools.len());
    if ok > 0 {
        texto.push_str(&format!(" · {ok} ✓"));
    }
    if err > 0 {
        texto.push_str(&format!(" · {err} ✗"));
    }
    if curso > 0 {
        texto.push_str(&format!(" · {curso} →"));
    }
    Line::from(Span::styled(
        recortar_ancho(&texto, ancho),
        Style::default().fg(tenue()).add_modifier(Modifier::BOLD),
    ))
}

/// Filas de las tools de un bloque del asistente: icono de estado, nombre y
/// resumen envueltos al ancho disponible, diff plegable (`Ctrl+D`) y tarjeta
/// agrupada cuando hay más de una tool. Con detalle `intermedio` o `completo`
/// añade argumentos y salida; `completo` despliega además el diff.
pub(crate) fn filas_de_tools(
    tools: &[ToolLinea],
    ancho: usize,
    diffs_visibles: bool,
    detalle: DetalleNivel,
) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let agrupada = tools.len() > 1;
    if agrupada {
        filas.push(fila_grupo_tools(tools, ancho));
    }
    let (prefijo, sangria) = prefijos_tool(agrupada);
    let ancho_util = ancho
        .saturating_sub(UnicodeWidthStr::width(prefijo) + 2)
        .max(1);
    for t in tools {
        let (icono, color) = match t.estado {
            ToolEstado::EnCurso => (Span::styled("→", Style::default().fg(tenue())), tenue()),
            ToolEstado::Ok => (Span::styled("✓", Style::default().fg(exito())), exito()),
            ToolEstado::Error => (Span::styled("✗", Style::default().fg(error())), error()),
        };
        let texto = if let Some(r) = &t.resumen {
            format!("{} {}", t.tool, r)
        } else {
            t.tool.clone()
        };
        let mut primera = true;
        for linea in texto.lines() {
            let filas_texto = if linea.is_empty() {
                vec![String::new()]
            } else {
                envolver_linea(linea, ancho_util)
            };
            for fila in filas_texto {
                filas.push(fila_tool(&icono, color, fila, primera, agrupada));
                primera = false;
            }
        }
        if primera {
            filas.push(fila_tool(&icono, color, String::new(), true, agrupada));
        }
        /* [V109] Detalle de la tool (`/detalle`, `Ctrl+E`): argumentos y
         * salida en `intermedio` y `completo`; el diff se despliega también
         * en `completo` sin esperar a `Ctrl+D`. */
        if detalle != DetalleNivel::Compacto {
            if let Some(valor) = &t.argumentos {
                filas.extend(detalle::filas_argumentos(valor, ancho, agrupada, detalle));
            }
            if let Some(salida) = &t.salida {
                filas.extend(detalle::filas_salida(
                    salida,
                    t.resumen.as_deref(),
                    ancho,
                    agrupada,
                    detalle,
                ));
            }
        }
        if let Some(diff) = &t.diff {
            if diffs_visibles || detalle == DetalleNivel::Completo {
                filas.extend(filas_de_diff(diff, ancho, agrupada));
            } else {
                /* [V75] Resumen plegado con el conteo `+A` verde y `−R` rojo. */
                filas.push(recortar_linea(resumen_diff(diff, sangria), ancho));
            }
        }
    }
    if agrupada {
        let pista = if tools.iter().any(|t| t.diff.is_some())
            && !(diffs_visibles || detalle == DetalleNivel::Completo)
        {
            "  └ Ctrl+D ver diffs"
        } else {
            "  └"
        };
        filas.push(Line::from(Span::styled(
            recortar_ancho(pista, ancho),
            Style::default().fg(tenue()),
        )));
    }
    filas
}

/// Estilo de una línea de diff según su prefijo (unified diff).
fn estilo_diff(linea: &str) -> Style {
    if linea.starts_with("+++") || linea.starts_with("---") {
        Style::default().fg(texto()).add_modifier(Modifier::BOLD)
    } else if linea.starts_with('+') {
        Style::default()
            .fg(diff_agregado())
            .bg(diff_fondo_agregado())
    } else if linea.starts_with('-') {
        Style::default()
            .fg(diff_eliminado())
            .bg(diff_fondo_eliminado())
    } else if linea.starts_with("@@") {
        Style::default()
            .fg(diff_contexto())
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(diff_contexto())
    }
}

/// Filas de un diff: líneas `+` verdes, `-` rojas, `@@` azuladas y contexto
/// tenue, envueltas al ancho útil y con tope de líneas.
fn filas_de_diff(diff: &str, ancho: usize, agrupada: bool) -> Vec<Line<'static>> {
    let mut filas = Vec::new();
    let (_, sangria) = prefijos_tool(agrupada);
    let ancho_util = ancho
        .saturating_sub(UnicodeWidthStr::width(sangria))
        .max(1);
    let lineas: Vec<&str> = diff.lines().collect();
    for linea in lineas.iter().take(MAX_DIFF_LINEAS) {
        let estilo = estilo_diff(linea);
        let filas_texto = if linea.is_empty() {
            vec![String::new()]
        } else {
            envolver_linea(linea, ancho_util)
        };
        for fila in filas_texto {
            filas.push(Line::from(vec![
                Span::raw(sangria),
                Span::styled(fila, estilo),
            ]));
        }
    }
    if lineas.len() > MAX_DIFF_LINEAS {
        filas.push(Line::from(Span::styled(
            format!("{sangria}… {} líneas más", lineas.len() - MAX_DIFF_LINEAS),
            Style::default().fg(tenue()),
        )));
    }
    filas
}

/// [V71] Pantalla de bienvenida cuando la conversación está vacía: workspace,
/// git, modo, modelo y atajos (estilo opencode).
pub(crate) fn filas_bienvenida(
    ui: &UiEstado,
    ancho: usize,
    cabecera: &str,
) -> Vec<Line<'static>> {
    let mut filas: Vec<Line<'static>> = Vec::new();
    filas.push(Line::from(vec![
        Span::styled(
            "  glory-harness",
            Style::default().fg(primario()).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ·  agente en tu terminal", Style::default().fg(tenue())),
    ]));
    filas.push(Line::default());
    let ruta = ui.workspace.as_deref().unwrap_or("(sin workspace)");
    let ruta_corta = acortar_ruta(ruta, ancho.saturating_sub(14).max(8));
    filas.push(fila_dato("workspace", &ruta_corta, texto(), ancho));
    let git = ui.git.as_deref().unwrap_or("(sin repo)");
    let color_git = if ui.git.is_some() { info() } else { tenue() };
    filas.push(fila_dato("git", git, color_git, ancho));
    let modo = format!("{} — {}", etiqueta_modo(&ui.modo), descripcion_modo(&ui.modo));
    filas.push(fila_dato("modo", &modo, color_modo(&ui.modo), ancho));
    let modelo = ui.modelo.clone().unwrap_or_else(|| {
        cabecera
            .split_once(" · ")
            .map(|(m, _)| m.to_string())
            .unwrap_or_else(|| cabecera.to_string())
    });
    filas.push(fila_dato("modelo", &modelo, texto(), ancho));
    filas.push(Line::default());
    filas.push(Line::from(Span::styled(
        recortar_ancho(
            "  escribe un mensaje y pulsa Enter · /ayuda para comandos",
            ancho,
        ),
        Style::default().fg(texto()),
    )));
    let atajos = [
        "  Tab modo · Ctrl+P paleta · Ctrl+E detalle",
        "  Ctrl+R razonamiento · Ctrl+D diffs · Ctrl+B panel · Ctrl+T pestaña",
        "  Ctrl+G inicio/final · / comandos · /ayuda",
    ];
    for linea in atajos {
        filas.push(Line::from(Span::styled(
            recortar_ancho(linea, ancho),
            Style::default().fg(tenue()),
        )));
    }
    filas
}

/// Fila `etiqueta  valor` de la bienvenida y del panel lateral (`panel.rs`).
pub(crate) fn fila_dato(etiqueta: &str, valor: &str, color: Color, ancho: usize) -> Line<'static> {
    let util = ancho.saturating_sub(13).max(1);
    Line::from(vec![
        Span::styled(format!("  {etiqueta:<10} "), Style::default().fg(tenue())),
        Span::styled(recortar_ancho(valor, util), Style::default().fg(color)),
    ])
}
