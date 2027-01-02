//! [V109] Pruebas del detalle de tools en la TUI (`/detalle`, `Ctrl+E`):
//! niveles, persistencia, render en 80x24 y 120x40 y atajos.

use super::*;
use crate::tui::bloques::filas_de_tools;
use crate::tui::detalle::{detalle_guardado, guardar_detalle, iniciar_detalle, NIVELES_DETALLE};

/// Serializa los tests que tocan `GLORY_DETALLE`/`GLORY_DETALLE_ARCHIVO`
/// (variables de entorno del proceso compartidas entre tests).
static DETALLE_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn tool_de_prueba() -> ToolLinea {
    ToolLinea {
        tool: "comando".into(),
        estado: ToolEstado::Ok,
        resumen: Some("exit 0".into()),
        diff: Some("@@ -1 +1 @@\n-viejo\n+nuevo".into()),
        argumentos: Some(serde_json::json!({"comando": "echo hola && echo mundo"})),
        salida: Some("hola\nmundo\n".into()),
    }
}

fn textos(filas: &[Line<'static>]) -> Vec<String> {
    filas.iter().map(|f| f.to_string()).collect()
}

fn ancho_de(fila: &Line<'static>) -> usize {
    fila.spans
        .iter()
        .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
        .sum()
}

/// Pantalla completa de un TestBackend `ancho`x`alto` como texto (misma
/// técnica que `pruebas.rs`: el `dibujar` real de la TUI).
fn pantalla_de(ui: &mut UiEstado, ancho: u16, alto: u16) -> String {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(ancho, alto);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::tui::render::dibujar(f, ui, "cabecera", ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    (0u16..alto)
        .map(|y| {
            (0u16..ancho)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn detalle_niveles_nombres_y_ciclo() {
    assert_eq!(NIVELES_DETALLE.join(","), "compacto,intermedio,completo");
    assert_eq!(
        DetalleNivel::desde_nombre(" Intermedio "),
        Some(DetalleNivel::Intermedio)
    );
    assert_eq!(
        DetalleNivel::desde_nombre("COMPLETO"),
        Some(DetalleNivel::Completo)
    );
    assert_eq!(
        DetalleNivel::desde_nombre("compacto"),
        Some(DetalleNivel::Compacto)
    );
    assert_eq!(DetalleNivel::desde_nombre("verborrea"), None);
    assert_eq!(DetalleNivel::Compacto.siguiente(), DetalleNivel::Intermedio);
    assert_eq!(DetalleNivel::Intermedio.siguiente(), DetalleNivel::Completo);
    assert_eq!(DetalleNivel::Completo.siguiente(), DetalleNivel::Compacto);
    assert_eq!(DetalleNivel::default(), DetalleNivel::Compacto);
}

#[tokio::test]
async fn detalle_persiste_y_arranca_con_el_guardado() {
    let _guard = DETALLE_ENV_LOCK.lock().await;
    let archivo = std::env::temp_dir().join(format!("gh-detalle-{}.txt", Uuid::new_v4()));
    std::env::set_var("GLORY_DETALLE_ARCHIVO", &archivo);
    std::env::remove_var("GLORY_DETALLE");
    assert_eq!(detalle_guardado(), None);
    assert_eq!(iniciar_detalle(), DetalleNivel::Compacto);
    guardar_detalle(DetalleNivel::Intermedio).expect("guardar detalle");
    assert_eq!(detalle_guardado(), Some(DetalleNivel::Intermedio));
    assert_eq!(iniciar_detalle(), DetalleNivel::Intermedio);
    // `GLORY_DETALLE` manda sobre el archivo; un valor inválido queda compacto.
    std::env::set_var("GLORY_DETALLE", "completo");
    assert_eq!(iniciar_detalle(), DetalleNivel::Completo);
    std::env::set_var("GLORY_DETALLE", "no-existe");
    assert_eq!(iniciar_detalle(), DetalleNivel::Compacto);
    std::env::remove_var("GLORY_DETALLE");
    let _ = std::fs::remove_file(&archivo);
    std::env::remove_var("GLORY_DETALLE_ARCHIVO");
}

#[test]
fn detalle_compacto_no_pinta_args_ni_salida() {
    let tools = vec![tool_de_prueba()];
    let filas = filas_de_tools(&tools, 80, false, DetalleNivel::Compacto);
    let vino = textos(&filas);
    assert!(vino[0].contains("✓ comando exit 0"), "vino: {vino:?}");
    assert!(!vino.iter().any(|t| t.contains("↳ args")), "vino: {vino:?}");
    assert!(!vino.iter().any(|t| t.contains("↳ salida")), "vino: {vino:?}");
    assert!(
        vino.iter().any(|t| t.contains("↳ diff +1 −1 (Ctrl+D)")),
        "vino: {vino:?}"
    );
    assert!(!vino.iter().any(|t| t.contains("-viejo")), "vino: {vino:?}");
}

#[test]
fn detalle_intermedio_pinta_args_y_salida_breve() {
    let tools = vec![tool_de_prueba()];
    let filas = filas_de_tools(&tools, 80, false, DetalleNivel::Intermedio);
    let vino = textos(&filas);
    assert!(
        vino.iter()
            .any(|t| t.contains("↳ args") && t.contains("\"comando\":\"echo hola && echo mundo\"")),
        "vino: {vino:?}"
    );
    assert!(
        vino.iter().any(|t| t.contains("↳ salida") && t.contains("hola")),
        "vino: {vino:?}"
    );
    assert!(vino.iter().any(|t| t.contains("mundo")), "vino: {vino:?}");
    // Sin `Ctrl+D` el diff sigue plegado en intermedio.
    assert!(
        vino.iter().any(|t| t.contains("↳ diff +1 −1 (Ctrl+D)")),
        "vino: {vino:?}"
    );
    assert!(!vino.iter().any(|t| t.contains("-viejo")), "vino: {vino:?}");
    for f in &filas {
        assert!(ancho_de(f) <= 80, "fila excede ancho: {f:?}");
    }
}

#[test]
fn detalle_completo_despliega_args_salida_y_diff() {
    let tools = vec![tool_de_prueba()];
    let filas = filas_de_tools(&tools, 80, false, DetalleNivel::Completo);
    let vino = textos(&filas);
    // Argumentos con sangría (JSON bonito) y salida desplegada.
    assert!(
        vino.iter().any(|t| t.contains("↳ args {")),
        "vino: {vino:?}"
    );
    assert!(
        vino.iter()
            .any(|t| t.contains("\"comando\": \"echo hola && echo mundo\"")),
        "vino: {vino:?}"
    );
    assert!(
        vino.iter().any(|t| t.contains("↳ salida") && t.contains("hola")),
        "vino: {vino:?}"
    );
    // El diff se despliega sin necesidad de `Ctrl+D`.
    assert!(vino.iter().any(|t| t.contains("-viejo")), "vino: {vino:?}");
    assert!(vino.iter().any(|t| t.contains("+nuevo")), "vino: {vino:?}");
    for f in &filas {
        assert!(ancho_de(f) <= 80, "fila excede ancho: {f:?}");
    }
}

#[test]
fn detalle_recorta_salidas_largas_con_aviso() {
    let mut tool = tool_de_prueba();
    tool.salida = Some((1..=10).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n"));
    let tools = vec![tool];
    let intermedio = textos(&filas_de_tools(&tools, 80, false, DetalleNivel::Intermedio));
    assert!(
        intermedio.iter().any(|t| t.contains("↳ salida") && t.contains("l1")),
        "vino: {intermedio:?}"
    );
    assert!(intermedio.iter().any(|t| t.contains("l4")), "vino: {intermedio:?}");
    assert!(!intermedio.iter().any(|t| t.contains("l5")), "vino: {intermedio:?}");
    assert!(
        intermedio.iter().any(|t| t.contains("… 6 líneas más")),
        "vino: {intermedio:?}"
    );
    let completo = textos(&filas_de_tools(&tools, 80, false, DetalleNivel::Completo));
    assert!(completo.iter().any(|t| t.contains("l10")), "vino: {completo:?}");
    assert!(!completo.iter().any(|t| t.contains("líneas más")), "vino: {completo:?}");
}

#[test]
fn detalle_salida_igual_al_resumen_no_se_repite() {
    let mut tool = tool_de_prueba();
    tool.resumen = Some("exit 0".into());
    tool.salida = Some("exit 0\n".into());
    let tools = vec![tool];
    let vino = textos(&filas_de_tools(&tools, 80, false, DetalleNivel::Completo));
    assert!(!vino.iter().any(|t| t.contains("↳ salida")), "vino: {vino:?}");
}

#[test]
fn detalle_agrupado_alinea_bajo_la_tarjeta() {
    let mut segundo = tool_de_prueba();
    segundo.tool = "file_read".into();
    segundo.diff = None;
    segundo.argumentos = Some(serde_json::json!({"rutas": ["a.txt", "b.txt"]}));
    segundo.salida = None;
    let tools = vec![tool_de_prueba(), segundo];
    let filas = filas_de_tools(&tools, 80, false, DetalleNivel::Intermedio);
    let vino = textos(&filas);
    assert!(vino[0].contains("┌ herramientas · 2"), "vino: {vino:?}");
    assert!(
        vino.iter().any(|t| t.starts_with("  │   ↳ args")),
        "vino: {vino:?}"
    );
    // En intermedio con diff sigue apareciendo la pista de `Ctrl+D`.
    assert!(
        vino.last().map(|t| t.contains("└ Ctrl+D ver diffs")).unwrap_or(false),
        "vino: {vino:?}"
    );
    // En completo el diff ya está desplegado: la pista no invita a Ctrl+D.
    let completo = textos(&filas_de_tools(&tools, 80, false, DetalleNivel::Completo));
    assert!(!completo.last().unwrap().contains("Ctrl+D"), "vino: {completo:?}");
    for f in &filas {
        assert!(ancho_de(f) <= 80, "fila excede ancho: {f:?}");
    }
}

#[tokio::test]
async fn ctrl_e_cicla_detalle_y_lo_persiste() {
    let _guard = DETALLE_ENV_LOCK.lock().await;
    let archivo = std::env::temp_dir().join(format!("gh-detalle-{}.txt", Uuid::new_v4()));
    std::env::set_var("GLORY_DETALLE_ARCHIVO", &archivo);
    std::env::remove_var("GLORY_DETALLE");
    let mut ui = UiEstado::nuevo();
    let mut hist: Vec<String> = Vec::new();
    let mut hidx = 0usize;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(4);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let ctrl_e = crossterm::event::KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
    assert_eq!(ui.detalle, DetalleNivel::Compacto);
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, ctrl_e).await;
    assert_eq!(ui.detalle, DetalleNivel::Intermedio);
    assert!(ui.estado.contains("detalle: intermedio"), "estado: {:?}", ui.estado);
    assert_eq!(
        std::fs::read_to_string(&archivo).expect("archivo de detalle"),
        "intermedio\n"
    );
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, ctrl_e).await;
    assert_eq!(ui.detalle, DetalleNivel::Completo);
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, ctrl_e).await;
    assert_eq!(ui.detalle, DetalleNivel::Compacto);
    assert_eq!(
        std::fs::read_to_string(&archivo).expect("archivo de detalle"),
        "compacto\n"
    );
    let _ = std::fs::remove_file(&archivo);
    std::env::remove_var("GLORY_DETALLE_ARCHIVO");
}

#[tokio::test]
async fn slash_detalle_cambia_nivel_sin_pasar_por_el_worker() {
    let _guard = DETALLE_ENV_LOCK.lock().await;
    let archivo = std::env::temp_dir().join(format!("gh-detalle-{}.txt", Uuid::new_v4()));
    std::env::set_var("GLORY_DETALLE_ARCHIVO", &archivo);
    std::env::remove_var("GLORY_DETALLE");
    let mut ui = UiEstado::nuevo();
    let mut hist: Vec<String> = Vec::new();
    let mut hidx = 0usize;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let enter = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    // `/detalle` a secas (con la sugerencia visible) muestra el nivel vigente.
    ui.entrada = "/detalle".into();
    ui.cursor = ui.entrada.chars().count();
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, enter).await;
    assert!(
        ui.estado.contains("detalle actual: compacto"),
        "estado: {:?}",
        ui.estado
    );
    assert!(rx.try_recv().is_err(), "/detalle no va al worker");
    // `/detalle Completo` aplica el nivel (sin distinguir mayúsculas) y lo guarda.
    ui.entrada = "/detalle Completo".into();
    ui.cursor = ui.entrada.chars().count();
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, enter).await;
    assert_eq!(ui.detalle, DetalleNivel::Completo);
    assert!(ui.estado.contains("detalle: completo"), "estado: {:?}", ui.estado);
    assert_eq!(
        std::fs::read_to_string(&archivo).expect("archivo de detalle"),
        "completo\n"
    );
    assert!(rx.try_recv().is_err(), "/detalle no va al worker");
    // Un nombre inválido avisa y deja el nivel como estaba.
    ui.entrada = "/detalle inmenso".into();
    ui.cursor = ui.entrada.chars().count();
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, enter).await;
    assert!(
        ui.estado.starts_with("✗ detalle desconocido"),
        "estado: {:?}",
        ui.estado
    );
    assert_eq!(ui.detalle, DetalleNivel::Completo);
    assert!(rx.try_recv().is_err());
    let _ = std::fs::remove_file(&archivo);
    std::env::remove_var("GLORY_DETALLE_ARCHIVO");
}

#[test]
fn detalle_se_ve_en_pantalla_80x24_y_120x40() {
    for (ancho, alto) in [(80u16, 24u16), (120, 40)] {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.tool_inicio(
            "comando".into(),
            Some(serde_json::json!({"comando": "echo hola && echo mundo"})),
        );
        ui.tool_fin(
            "comando",
            true,
            Some("exit 0".into()),
            Some("@@ -1 +1 @@\n-viejo\n+nuevo".into()),
            Some("hola\nmundo\n".into()),
        );
        let compacto = pantalla_de(&mut ui, ancho, alto);
        assert!(compacto.contains("✓ comando exit 0"), "compacto: {compacto}");
        assert!(!compacto.contains("↳ args"), "compacto: {compacto}");
        ui.fijar_detalle(DetalleNivel::Intermedio);
        let intermedio = pantalla_de(&mut ui, ancho, alto);
        assert!(intermedio.contains("↳ args"), "intermedio: {intermedio}");
        assert!(intermedio.contains("↳ salida"), "intermedio: {intermedio}");
        assert!(intermedio.contains("hola"), "intermedio: {intermedio}");
        assert!(intermedio.contains("↳ diff +1 −1"), "intermedio: {intermedio}");
        assert!(!intermedio.contains("-viejo"), "intermedio: {intermedio}");
        ui.fijar_detalle(DetalleNivel::Completo);
        let completo = pantalla_de(&mut ui, ancho, alto);
        assert!(completo.contains("\"comando\": \"echo hola && echo mundo\""), "completo: {completo}");
        assert!(completo.contains("-viejo"), "completo: {completo}");
        assert!(completo.contains("+nuevo"), "completo: {completo}");
        assert!(completo.contains("mundo"), "completo: {completo}");
    }
}

#[test]
fn ayuda_y_bienvenida_mencionan_detalle() {
    let mut ui = UiEstado::nuevo();
    ui.push_aviso(crate::tui::paleta::AYUDA_TUI.to_string());
    let ayuda = pantalla_de(&mut ui, 80, 24);
    assert!(ayuda.contains("/detalle [compacto|intermedio|completo]"), "ayuda: {ayuda}");
    assert!(ayuda.contains("Ctrl+E detalle"), "ayuda: {ayuda}");
    let mut ui = UiEstado::nuevo();
    let bienvenida = pantalla_de(&mut ui, 80, 24);
    assert!(bienvenida.contains("Ctrl+E detalle"), "bienvenida: {bienvenida}");
}
