//! Pruebas unitarias de la TUI (entrada, scroll, render y prompt).

use super::*;
use crate::tui::render::a_lineas;
use crate::tui::bloques::filas_de_tools;
use crate::tui::render::filas_visibles;
use crate::tui::render::alto_prompt;
use crate::tui::teclado::manejar_raton;
use crate::tui::entrada::cursor_en_filas;
use crate::tui::entrada::filas_de_entrada;
use crate::tui::entrada::fin_de_linea;
use crate::tui::entrada::inicio_de_linea;
use crate::tui::texto::envolver_con_prefijo;
use crate::tui::texto::envolver_linea;

/// [V79/V80] Serializa los tests que tocan `GLORY_TEMA`/`GLORY_TEMA_ARCHIVO`
/// y el tema vigente (estado global del proceso). Mutex async: un guard de
/// `std::sync` retenido sobre `.await` lo rechaza clippy (`await_holding_lock`).
static TEMA_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    #[test]
    fn entrada_inserta_y_retrocede_con_utf8() {
        let mut ui = UiEstado::nuevo();
        for c in "hola".chars() {
            ui.insertar(c);
        }
        assert_eq!(ui.entrada, "hola");
        assert_eq!(ui.cursor, 4);

        ui.retroceder();
        assert_eq!(ui.entrada, "hol");
        assert_eq!(ui.cursor, 3);

        // Retroceder en el inicio no hace nada (ni pánico ni cursor negativo).
        for _ in 0..10 {
            ui.retroceder();
        }
        assert_eq!(ui.entrada, "");
        assert_eq!(ui.cursor, 0);
    }

    #[test]
    fn entrada_utf8_no_paniquea_con_acentos() {
        // Bug real 02-09-2026: insertar/retroceder con índices de bytes
        // paniqueaba con "char boundary" al escribir "café" y editar después.
        let mut ui = UiEstado::nuevo();
        for c in "café".chars() {
            ui.insertar(c);
        }
        assert_eq!(ui.entrada, "café");
        assert_eq!(ui.cursor, 4);

        // Retroceder un acento (é = 2 bytes) no debe paniquear.
        ui.retroceder();
        assert_eq!(ui.entrada, "caf");
        assert_eq!(ui.cursor, 3);

        // Insertar en medio con acentos presentes (la é queda intacta).
        ui.cursor = 1;
        ui.insertar('X');
        assert_eq!(ui.entrada, "cXaf");
        assert_eq!(ui.cursor, 2);
    }

    #[test]
    fn cursor_se_mantiene_dentro_de_la_entrada() {
        let mut ui = UiEstado::nuevo();
        ui.insertar('a');
        ui.insertar('b');
        assert_eq!(ui.cursor, 2);

        // Left/Right solo se mueven dentro de [0, len]: los extremos se saturan.
        ui.cursor = ui.cursor.saturating_sub(1);
        ui.cursor = ui.cursor.saturating_sub(1);
        ui.cursor = ui.cursor.saturating_sub(1);
        assert_eq!(ui.cursor, 0);
        ui.cursor = (ui.cursor + 1).min(ui.entrada.chars().count());
        ui.cursor = (ui.cursor + 1).min(ui.entrada.chars().count());
        assert_eq!(ui.cursor, 2);
        ui.cursor = (ui.cursor + 1).min(ui.entrada.chars().count());
        assert_eq!(ui.cursor, 2); // el extremo derecho se satura
    }

    #[test]
    fn insertar_en_medio_respeta_el_cursor() {
        let mut ui = UiEstado::nuevo();
        for c in "ab".chars() {
            ui.insertar(c);
        }
        ui.cursor = 1; // mover al medio
        ui.insertar('X');
        assert_eq!(ui.entrada, "aXb");
        assert_eq!(ui.cursor, 2);
    }

    #[test]
    fn byte_index_maneja_utf8() {
        let s = "café";
        // char 3 = 'é' empieza en el byte 3; el final (char 4) es el byte 5.
        assert_eq!(byte_index(s, 3), 3);
        assert_eq!(byte_index(s, 4), 5);
        assert_eq!(byte_index(s, 10), 5); // satura al final sin pánico
    }

    #[test]
    fn envolver_linea_respeta_el_ancho() {
        let filas = envolver_linea("hola mundo ancho", 8);
        for f in &filas {
            assert!(
                UnicodeWidthStr::width(f.as_str()) <= 8,
                "fila {f:?} excede el ancho 8"
            );
        }
        assert_eq!(filas, vec!["hola", "mundo", "ancho"]);
    }

    #[test]
    fn envolver_linea_no_pierde_palabras() {
        let texto = "uno dos tres cuatro cinco seis siete ocho nueve diez";
        let filas = envolver_linea(texto, 12);
        let unido: String = filas.join(" ");
        // Las palabras se conservan (unir filas con espacio debe reconstruir).
        assert!(unido.starts_with("uno"), "vino: {unido}");
        assert!(unido.ends_with("diez"), "vino: {unido}");
    }

    #[test]
    fn envolver_linea_parte_palabras_muy_largas() {
        // Una palabra más ancha que la línea se parte sin desbordar.
        let palabra = "x".repeat(30);
        let filas = envolver_linea(&palabra, 10);
        assert!(filas.len() >= 3);
        for f in &filas {
            assert!(UnicodeWidthStr::width(f.as_str()) <= 10);
        }
        assert_eq!(filas.concat(), palabra);
    }

    #[test]
    fn envolver_con_prefijo_indenta_primera_fila() {
        let filas = envolver_con_prefijo("hola mundo", 12, "» ");
        assert!(filas[0].starts_with("» "), "vino: {:?}", filas);
        // La segunda fila lleva el colgante del mismo ancho que el prefijo.
        if filas.len() > 1 {
            assert!(filas[1].starts_with("  "), "vino: {:?}", filas);
        }
    }

    #[test]
    fn bloques_usuario_y_asistente_se_apilan() {
        let mut ui = UiEstado::nuevo();
        ui.push_usuario("hola".into());
        ui.push_asistente();
        ui.push_token("mundo");
        assert_eq!(ui.mensajes.len(), 2);
        assert_eq!(ui.mensajes[0].rol, Rol::Usuario);
        assert_eq!(ui.mensajes[1].rol, Rol::Asistente);
        assert_eq!(ui.mensajes[1].cuerpo, "mundo");
    }

    #[test]
    fn push_token_acumula_en_el_bloque_actual() {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.push_token("Ho");
        ui.push_token("la");
        assert_eq!(ui.mensajes.last().unwrap().cuerpo, "Hola");
    }

    #[test]
    fn markdown_negrita_y_codigo() {
        let linea = Line::from(crate::tui::texto::render_markdown_spans(
            "Hola **mundo** con `código`",
        ));
        let texto = linea.to_string();
        assert!(texto.contains("mundo"), "esperaba texto, vino: {texto}");
        assert!(texto.contains("código"));
    }

    #[test]
    fn tools_se_marcan_ok_y_error() {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.tool_inicio("file_read".into(), None);
        ui.tool_fin("file_read", true, None, None, None);
        let bloque = ui.mensajes.last().unwrap();
        assert_eq!(bloque.tools.len(), 1);
        assert_eq!(bloque.tools[0].estado, ToolEstado::Ok);

        ui.tool_inicio("bash".into(), None);
        ui.tool_fin("bash", false, Some("exit 1".into()), None, None);
        let bloque = ui.mensajes.last().unwrap();
        assert_eq!(bloque.tools.len(), 2);
        assert_eq!(bloque.tools[1].estado, ToolEstado::Error);
        assert_eq!(bloque.tools[1].resumen.as_deref(), Some("exit 1"));
    }

    #[test]
    fn a_lineas_produce_una_fila_por_entrada_logica() {
        let mut ui = UiEstado::nuevo();
        ui.push_usuario("hola".into());
        ui.push_asistente();
        ui.push_token("una **frase** con `código` y tools");
        ui.tool_inicio("file_read".into(), None);
        ui.tool_fin("file_read", true, None, None, None);
        // Líneas: cabecera usuario + 1 cuerpo; cabecera asistente + cuerpo
        // envuelto + tool. El ancho 80 no corta el texto corto.
        let lineas = a_lineas(&mut ui, 80);
        assert!(lineas.len() >= 4, "vino: {}", lineas.len());
    }

    /// [059A-S6] Regresión del render acotado: `filas_visibles` (la ruta real
    /// por frame) debe producir el MISMO contenido que la envoltura completa
    /// (`a_lineas`), nunca devolver más filas que la ventana, y el prefijo
    /// cacheado debe permanecer estable mientras el streaming solo crece la
    /// cola abierta. Benchmark medido (release): 4.151 µs/frame → 60 µs/frame
    /// en streaming y 22 µs/frame idle con 1.440 filas de historial.
    #[test]
    fn render_acotado_equivale_a_envoltura_completa() {
        let mut ui = UiEstado::nuevo();
        for i in 0..40 {
            ui.push_usuario(format!(
                "mensaje {i}: \u{00bf}qu\u{00e9} tal va la cosa por aqu\u{00ed} con textos que envuelven en varias l\u{00ed}neas visuales? lorem ipsum dolor sit amet consectetur adipiscing elit"
            ));
            ui.push_asistente();
            for t in 0..4 {
                ui.push_token(&format!(
                    "p\u{00e1}rrafo {t}: una **frase en negrita** con `c\u{00f3}digo` y texto suficiente para que el envoltorio corte en varias filas porque es bastante largo "
                ));
            }
            ui.tool_inicio("file_read".into(), None);
            ui.tool_fin(
                "file_read",
                true,
                Some("120 l\u{00ed}neas le\u{00ed}das".into()),
                None, None
            );
        }
        // (1) Total coherente y ventana acotada.
        let (v0, total) = filas_visibles(&mut ui, 80, 25);
        assert_eq!(a_lineas(&mut ui, 80).len(), total, "total divergente");
        assert!(!v0.is_empty() && v0.len() <= 25, "vino: {}", v0.len());
        assert!(total > 100, "vino: {}", total);
        // (2) Streaming: el prefijo (primeras filas) no cambia al crecer la cola.
        let base = a_lineas(&mut ui, 80);
        let prefijo = base[..5].to_vec();
        ui.push_usuario("pregunta nueva para abrir turno y streamear".into());
        ui.push_asistente();
        for _ in 0..60 {
            ui.push_token("m\u{00e1}s tokens de la respuesta gener\u{00e1}ndose poco a poco ");
            let (v, tot) = filas_visibles(&mut ui, 80, 25);
            assert!(v.len() <= 25 && tot > 100);
        }
        let despues = a_lineas(&mut ui, 80);
        assert_eq!(
            &despues[..5],
            &prefijo[..],
            "el streaming corrompi\u{00f3} el prefijo cacheado"
        );
        // (3) Resize: otro ancho re-envuelve sin romper el invariante.
        let (_, t60) = filas_visibles(&mut ui, 60, 25);
        assert_eq!(a_lineas(&mut ui, 60).len(), t60, "resize divergente");
        // (4) Scroll manual: la ventana cabe en el rango y el total se conserva.
        ui.siguiendo_final = false;
        ui.scroll_manual = 1000; // se clampea al máximo real
        let (v3, t3) = filas_visibles(&mut ui, 60, 25);
        assert_eq!(a_lineas(&mut ui, 60).len(), t3);
        assert_eq!(v3.len(), 25, "scroll manual: ventana incompleta");
    }

    #[test]
    fn scroll_desde_el_final_no_salta_al_inicio() {
        let mut ui = UiEstado::nuevo();
        for i in 0..40 {
            ui.push_usuario(format!(
                "mensaje {i} con texto suficiente para ocupar varias filas visuales en la ventana"
            ));
            ui.push_asistente();
            ui.push_token("respuesta del asistente");
        }
        let (_, total) = filas_visibles(&mut ui, 40, 10);
        assert!(total > 100, "vino: {total}");
        let max_scroll = ui.max_scroll;
        assert!(max_scroll > 20, "max_scroll={max_scroll}");

        // PgUp desde el final: sube 10 filas, no salta al inicio.
        ui.scroll_arriba(10);
        assert!(!ui.siguiendo_final);
        assert_eq!(ui.scroll_manual, max_scroll - 10);
        let (vis, _) = filas_visibles(&mut ui, 40, 10);
        assert_eq!(vis.len(), 10);

        // PgDn vuelve al final.
        ui.scroll_abajo(10);
        assert!(ui.siguiendo_final);
        assert_eq!(ui.scroll_manual, max_scroll);

        // Desde arriba, bajar poco no salta al final.
        ui.scroll_arriba(max_scroll);
        assert_eq!(ui.scroll_manual, 0);
        assert!(!ui.siguiendo_final);
        ui.scroll_abajo(3);
        assert!(!ui.siguiendo_final);
        assert_eq!(ui.scroll_manual, 3);
    }

    #[test]
    fn rueda_arriba_sube_y_rueda_abajo_baja() {
        let mut ui = UiEstado::nuevo();
        for i in 0..40 {
            ui.push_usuario(format!("mensaje {i} con texto largo para generar filas"));
            ui.push_asistente();
            ui.push_token("respuesta");
        }
        let (_, _) = filas_visibles(&mut ui, 40, 10);
        let max_scroll = ui.max_scroll;
        assert!(max_scroll > 10);
        let arriba = crossterm::event::MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        assert!(manejar_raton(&mut ui, arriba));
        assert!(!ui.siguiendo_final);
        assert_eq!(ui.scroll_manual, max_scroll - 3);
        let arriba2 = crossterm::event::MouseEvent {
            kind: MouseEventKind::ScrollUp,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        assert!(manejar_raton(&mut ui, arriba2));
        assert_eq!(ui.scroll_manual, max_scroll - 6);
        let abajo = crossterm::event::MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        assert!(manejar_raton(&mut ui, abajo));
        assert_eq!(ui.scroll_manual, max_scroll - 3);
        let abajo2 = crossterm::event::MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        assert!(manejar_raton(&mut ui, abajo2));
        assert!(ui.siguiendo_final);
        assert_eq!(ui.scroll_manual, max_scroll);
    }

    /// Extrae el número de `↓ N filas abajo` del título de la conversación.
    fn filas_abajo_en(pantalla: &str) -> usize {
        let i = pantalla.find("↓ ").expect("sin indicador de filas abajo");
        let resto = &pantalla[i + "↓ ".len()..];
        let fin = resto.find(" filas abajo").expect("sin 'filas abajo'");
        resto[..fin].trim().parse().expect("número de filas")
    }

    #[test]
    fn titulo_conversacion_indica_filas_abajo_al_desplazarse() {
        let mut ui = UiEstado::nuevo();
        for i in 0..40 {
            ui.push_usuario(format!(
                "mensaje {i} con texto suficiente para ocupar varias filas visuales en la ventana"
            ));
            ui.push_asistente();
            ui.push_token("respuesta del asistente");
        }
        let pantalla = pantalla_80x24(&mut ui, "");
        assert!(pantalla.contains(" conversación "), "pantalla: {pantalla}");
        assert!(
            !pantalla.contains("filas abajo"),
            "sin desplazar no hay indicador: {pantalla}"
        );

        ui.scroll_arriba(10);
        let pantalla = pantalla_80x24(&mut ui, "");
        assert!(pantalla.contains("filas abajo"), "pantalla: {pantalla}");
        assert!(pantalla.contains("Ctrl+Alt+G"), "pantalla: {pantalla}");
        assert!(filas_abajo_en(&pantalla) >= 10, "pantalla: {pantalla}");

        ui.scroll_final();
        let pantalla = pantalla_80x24(&mut ui, "");
        assert!(
            !pantalla.contains("filas abajo"),
            "al volver al final desaparece: {pantalla}"
        );
    }

    #[test]
    fn titulo_conversacion_cuenta_filas_nuevas_al_llegar_tokens() {
        let mut ui = UiEstado::nuevo();
        for i in 0..40 {
            ui.push_usuario(format!("mensaje {i} con texto largo para generar filas"));
            ui.push_asistente();
            ui.push_token("respuesta");
        }
        let _ = pantalla_80x24(&mut ui, "");
        ui.scroll_arriba(5);
        let antes = filas_abajo_en(&pantalla_80x24(&mut ui, ""));
        ui.push_asistente();
        ui.push_token("texto nuevo que alarga la respuesta mientras el usuario sigue arriba");
        let despues = filas_abajo_en(&pantalla_80x24(&mut ui, ""));
        assert!(despues > antes, "antes={antes} despues={despues}");
    }

    #[test]
    fn titulo_conversacion_sin_desbordamiento_no_muestra_indicador() {
        let mut ui = UiEstado::nuevo();
        ui.push_usuario("hola".into());
        ui.scroll_arriba(10);
        let pantalla = pantalla_80x24(&mut ui, "");
        assert!(pantalla.contains(" conversación "), "pantalla: {pantalla}");
        assert!(!pantalla.contains("filas abajo"), "pantalla: {pantalla}");
        assert!(!pantalla.contains("desplazado"), "pantalla: {pantalla}");
    }

    #[test]
    fn filas_de_entrada_parte_por_salto_y_envuelve_por_ancho() {
        let filas = filas_de_entrada("uno\ndos", 10);
        assert_eq!(
            filas,
            vec![("uno".to_string(), 0), ("dos".to_string(), 4)]
        );
        let filas = filas_de_entrada("0123456789abc", 10);
        assert_eq!(
            filas,
            vec![("0123456789".to_string(), 0), ("abc".to_string(), 10)]
        );
        // Fila llena al final: deja una fila vacía para el cursor.
        let filas = filas_de_entrada("0123456789", 10);
        assert_eq!(
            filas,
            vec![("0123456789".to_string(), 0), (String::new(), 10)]
        );
        // Línea vacía intermedia.
        let filas = filas_de_entrada("a\n\nb", 10);
        assert_eq!(
            filas,
            vec![
                ("a".to_string(), 0),
                (String::new(), 2),
                ("b".to_string(), 3)
            ]
        );
        // Entrada vacía: una fila vacía.
        assert_eq!(filas_de_entrada("", 10), vec![(String::new(), 0)]);
    }

    #[test]
    fn cursor_en_filas_mapea_fin_de_linea_y_continuacion() {
        let filas = filas_de_entrada("uno\ndos", 10);
        assert_eq!(cursor_en_filas(&filas, 0), (0, 0));
        assert_eq!(cursor_en_filas(&filas, 3), (0, 3));
        assert_eq!(cursor_en_filas(&filas, 4), (1, 0));
        assert_eq!(cursor_en_filas(&filas, 7), (1, 3));
        let filas = filas_de_entrada("0123456789abc", 10);
        assert_eq!(cursor_en_filas(&filas, 10), (1, 0));
        assert_eq!(cursor_en_filas(&filas, 13), (1, 3));
        let filas = filas_de_entrada("0123456789", 10);
        assert_eq!(cursor_en_filas(&filas, 10), (1, 0));
    }

    #[test]
    fn inicio_y_fin_de_linea_con_saltos() {
        assert_eq!(inicio_de_linea("uno\ndos", 6), 4);
        assert_eq!(inicio_de_linea("uno\ndos", 2), 0);
        assert_eq!(fin_de_linea("uno\ndos", 1), 3);
        assert_eq!(fin_de_linea("uno\ndos", 4), 7);
        assert_eq!(fin_de_linea("uno\ndos", 3), 3);
        assert_eq!(inicio_de_linea("hola", 2), 0);
        assert_eq!(fin_de_linea("hola", 2), 4);
    }

    #[test]
    fn prompt_pinta_cursor_en_la_columna_del_texto() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut ui = UiEstado::nuevo();
        ui.entrada = "hola".into();
        ui.cursor = 4;
        terminal
            .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
            .unwrap();
        let pos = terminal.get_cursor_position().unwrap();
        assert_eq!((pos.x, pos.y), (7, 9), "cursor en posición inesperada");
        let buf = terminal.backend().buffer();
        let fila: String = (0u16..40u16)
            .map(|x| buf.cell((x, 9u16)).map(|c| c.symbol()).unwrap_or(" "))
            .collect();
        assert!(fila.contains("> hola"), "fila del prompt: {fila:?}");
    }

    #[test]
    fn prompt_largo_mantiene_cursor_visible() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let backend = TestBackend::new(20, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut ui = UiEstado::nuevo();
        ui.entrada = "0123456789abcdefghij".into();
        ui.cursor = ui.entrada.chars().count();
        terminal
            .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
            .unwrap();
        let pos = terminal.get_cursor_position().unwrap();
        // Área de texto: 20 - 2 (borde) - 2 ("> ") = 16 columnas; el cursor
        // debe quedar dentro del borde derecho (x <= 18).
        assert!(pos.x <= 18, "cursor fuera del área: {}", pos.x);
        assert!(pos.x >= 3, "cursor antes del texto: {}", pos.x);
    }

    #[test]
    fn prompt_multilinea_crece_y_pinta_dos_filas() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut ui = UiEstado::nuevo();
        ui.entrada = "uno\ndos".into();
        ui.cursor = 7;
        terminal
            .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
            .unwrap();
        let pos = terminal.get_cursor_position().unwrap();
        // Prompt de 4 filas (borde + 2 + borde): ocupa y=7..10; cursor en la
        // segunda fila (y=9), columna 3 tras "> " → x = 1 + 2 + 3 = 6.
        assert_eq!((pos.x, pos.y), (6, 9), "cursor multilínea inesperado");
        let buf = terminal.backend().buffer();
        let fila = |y: u16| -> String {
            (0u16..40u16)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect()
        };
        assert!(fila(8).contains("> uno"), "fila 1: {:?}", fila(8));
        assert!(fila(9).contains("  dos"), "fila 2: {:?}", fila(9));
        assert_eq!(alto_prompt("uno\ndos", 40), 4);
        assert_eq!(alto_prompt("", 40), 3);
        assert_eq!(alto_prompt(&"x\n".repeat(10), 40), 2 + 6);
    }

    #[test]
    fn prompt_multilinea_larga_se_desplaza_con_el_cursor() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let backend = TestBackend::new(40, 16);
        let mut terminal = Terminal::new(backend).unwrap();
        let mut ui = UiEstado::nuevo();
        ui.entrada = (1..=8)
            .map(|i| format!("l{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        ui.cursor = ui.entrada.chars().count();
        terminal
            .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
            .unwrap();
        let pos = terminal.get_cursor_position().unwrap();
        let buf = terminal.backend().buffer();
        let pantalla: String = (0u16..16u16)
            .map(|y| {
                (0u16..40u16)
                    .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        // 8 filas > 6 visibles: se muestran l3..l8 y el cursor queda en la
        // última fila visible (y = 16 - 1 barra - 1 borde - 1 = 13).
        assert_eq!(pos.y, 13, "cursor fuera de la ventana del prompt");
        assert!(pantalla.contains("l8"), "pantalla: {pantalla}");
        assert!(!pantalla.contains("l1"), "l1 no debe verse: {pantalla}");
    }

    #[test]
    fn tools_envuelven_sin_desbordar_y_alinean_continuacion() {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.tool_inicio("bash".into(), None);
        ui.tool_fin(
            "bash",
            false,
            Some(
                "error muy largo que necesita envolverse en varias filas para probar el ancho"
                    .into(),
            ),
            None, None
        );
        let bloque = ui.mensajes.last().unwrap();
        let filas = filas_de_tools(&bloque.tools, 30, true, DetalleNivel::Compacto);
        assert!(filas.len() >= 2, "vino: {}", filas.len());
        for f in &filas {
            let ancho: usize = f
                .spans
                .iter()
                .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
                .sum();
            assert!(ancho <= 30, "fila excede ancho {ancho}: {f:?}");
        }
        let primera = filas[0].to_string();
        assert!(primera.starts_with("  ✗ "), "vino: {primera:?}");
        let segunda = filas[1].to_string();
        assert!(segunda.starts_with("    "), "vino: {segunda:?}");
    }

    #[test]
    fn lineas_en_blanco_se_conservan() {
        let mut ui = UiEstado::nuevo();
        ui.push_usuario("uno\n\ndos".into());
        ui.push_asistente();
        ui.push_token("a\n\nb");
        let lineas = a_lineas(&mut ui, 40);
        // usuario (cabecera + 3) + separador + asistente (cabecera + 3) = 9.
        assert_eq!(lineas.len(), 9, "vino: {}", lineas.len());
        assert_eq!(lineas[2].to_string(), "▌");
        assert_eq!(lineas[4].to_string(), "");
        assert_eq!(lineas[7].to_string(), "");
    }

    #[test]
    fn markdown_negrita_sobrevive_al_envoltorio() {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.push_token("**una frase en negrita bastante larga para envolver en varias filas**");
        let lineas = a_lineas(&mut ui, 20);
        assert!(lineas.len() > 2, "vino: {}", lineas.len());
        let cuerpo = &lineas[1..];
        let texto: String = cuerpo
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !texto.contains("**"),
            "quedaron marcadores literales: {texto:?}"
        );
        assert!(texto.contains("negrita"));
        for l in cuerpo {
            for s in l.spans.iter().skip(1) {
                if !s.content.trim().is_empty() {
                    assert!(
                        s.style.add_modifier.contains(Modifier::BOLD),
                        "span sin negrita: {:?}",
                        s.content
                    );
                }
            }
        }
    }

    #[test]
    fn markdown_codigo_sobrevive_al_envoltorio() {
        let mut ui = UiEstado::nuevo();
        ui.push_asistente();
        ui.push_token("`una expresion de codigo bastante larga para envolver en varias filas`");
        let lineas = a_lineas(&mut ui, 20);
        let cuerpo = &lineas[1..];
        let texto: String = cuerpo
            .iter()
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            !texto.contains('`'),
            "quedaron backticks literales: {texto:?}"
        );
        for l in cuerpo {
            for s in l.spans.iter().skip(1) {
                if !s.content.trim().is_empty() {
                    assert_eq!(
                        s.style.fg,
                        Some(crate::tui::paleta::exito()),
                        "span sin verde de código: {:?}",
                        s.content
                    );
                }
            }
        }
    }

#[test]
fn diff_se_pinta_con_colores_y_sin_desbordar() {
    let mut ui = UiEstado::nuevo();
    ui.push_asistente();
    ui.tool_inicio("file_patch".into(), None);
    ui.tool_fin(
        "file_patch",
        true,
        Some("1 archivo".into()),
        Some("@@ -1 +1 @@\n-viejo\n+nuevo\n contexto".into()), None
    );
    let bloque = ui.mensajes.last().unwrap();
    let filas = filas_de_tools(&bloque.tools, 30, true, DetalleNivel::Compacto);
    let textos: Vec<String> = filas.iter().map(|f| f.to_string()).collect();
    assert!(textos.iter().any(|t| t.contains("-viejo")), "vino: {textos:?}");
    assert!(textos.iter().any(|t| t.contains("+nuevo")), "vino: {textos:?}");
    for f in &filas {
        let ancho: usize = f
            .spans
            .iter()
            .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        assert!(ancho <= 30, "fila excede ancho {ancho}: {f:?}");
    }
    let fila_mas = filas
        .iter()
        .find(|f| f.to_string().contains("+nuevo"))
        .unwrap();
    assert_eq!(
        fila_mas.spans.last().unwrap().style.fg,
        Some(crate::tui::paleta::diff_agregado())
    );
    let fila_menos = filas
        .iter()
        .find(|f| f.to_string().contains("-viejo"))
        .unwrap();
    assert_eq!(
        fila_menos.spans.last().unwrap().style.fg,
        Some(crate::tui::paleta::diff_eliminado())
    );
}

#[test]
fn tool_ok_muestra_resumen() {
    let mut ui = UiEstado::nuevo();
    ui.push_asistente();
    ui.tool_inicio("file_read".into(), None);
    ui.tool_fin("file_read", true, Some("120 líneas".into()), None, None);
    let bloque = ui.mensajes.last().unwrap();
    let filas = filas_de_tools(&bloque.tools, 40, true, DetalleNivel::Compacto);
    assert!(filas[0].to_string().contains("file_read 120 líneas"));
}

#[test]
fn paleta_abre_navega_y_cierra() {
    let mut ui = UiEstado::nuevo();
    assert!(!ui.paleta_abierta);
    ui.abrir_paleta();
    assert!(ui.paleta_abierta);
    assert_eq!(ui.comando_paleta_actual(), Some("/ayuda"));
    ui.paleta_abajo();
    assert_eq!(ui.comando_paleta_actual(), Some("/modo"));
    ui.paleta_abajo();
    assert_eq!(ui.comando_paleta_actual(), Some("/plan"));
    ui.paleta_arriba();
    ui.paleta_arriba();
    assert_eq!(ui.comando_paleta_actual(), Some("/ayuda"));
    ui.paleta_arriba();
    assert_eq!(ui.paleta_idx, 0);
    ui.cerrar_paleta();
    assert!(!ui.paleta_abierta);
}

#[test]
fn atajos_scroll_inicio_y_final() {
    let mut ui = UiEstado::nuevo();
    ui.max_scroll = 50;
    ui.scroll_manual = 20;
    ui.siguiendo_final = false;
    ui.scroll_inicio();
    assert_eq!(ui.scroll_manual, 0);
    assert!(!ui.siguiendo_final);
    ui.scroll_final();
    assert_eq!(ui.scroll_manual, 50);
    assert!(ui.siguiendo_final);
}

#[test]
fn dibujar_paleta_muestra_comandos() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiEstado::nuevo();
    ui.abrir_paleta();
    terminal
        .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    let pantalla: String = (0u16..24u16)
        .map(|y| {
            (0u16..80u16)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(pantalla.contains("/ayuda"), "pantalla: {pantalla}");
    assert!(pantalla.contains("/salir"), "pantalla: {pantalla}");
    assert!(pantalla.contains("comandos"), "pantalla: {pantalla}");
}

#[test]
fn bloques_se_separan_con_linea_en_blanco() {
    let mut ui = UiEstado::nuevo();
    ui.push_usuario("uno".into());
    ui.push_asistente();
    ui.push_token("dos");
    let lineas = a_lineas(&mut ui, 40);
    let textos: Vec<String> = lineas.iter().map(|l| l.to_string()).collect();
    let pos = textos.iter().position(|t| t.is_empty()).expect("sin separador");
    assert!(pos > 0, "separador al inicio: {textos:?}");
    assert!(textos[pos + 1].starts_with("asistente"));
}

#[test]
fn dibujar_conversacion_muestra_usuario_tool_y_diff() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiEstado::nuevo();
    ui.push_usuario("arregla el bug".into());
    ui.push_asistente();
    ui.push_token("Listo, parcheé el archivo.");
    ui.tool_inicio("file_patch".into(), None);
    ui.tool_fin(
        "file_patch",
        true,
        Some("src/lib.rs".into()),
        Some("@@ -1 +1 @@\n-viejo\n+nuevo".into()), None
    );
    terminal
        .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    let pantalla: String = (0u16..24u16)
        .map(|y| {
            (0u16..80u16)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(pantalla.contains("▌ tú"), "pantalla: {pantalla}");
    assert!(pantalla.contains("arregla el bug"), "pantalla: {pantalla}");
    assert!(pantalla.contains("asistente"), "pantalla: {pantalla}");
    assert!(pantalla.contains("✓ file_patch src/lib.rs"), "pantalla: {pantalla}");
    /* [V71] Los diffs nacen plegados (`Ctrl+D` los despliega). */
    assert!(pantalla.contains("↳ diff +1 −1 (Ctrl+D)"), "pantalla: {pantalla}");
    assert!(!pantalla.contains("-viejo"), "plegado: {pantalla}");
    ui.alternar_diffs();
    terminal
        .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    let pantalla: String = (0u16..24u16)
        .map(|y| {
            (0u16..80u16)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(pantalla.contains("-viejo"), "desplegado: {pantalla}");
    assert!(pantalla.contains("+nuevo"), "desplegado: {pantalla}");
}

/// Pantalla completa de un TestBackend 80x24 como texto (una fila por línea).
fn pantalla_80x24(ui: &mut UiEstado, estado: &str) -> String {
    pantalla_de(ui, 80, 24, estado)
}

/// Pantalla completa de un TestBackend `ancho`x`alto` como texto.
fn pantalla_de(ui: &mut UiEstado, ancho: u16, alto: u16, estado: &str) -> String {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(ancho, alto);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal
        .draw(|f| crate::tui::render::dibujar(f, ui, "cabecera", estado))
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
fn texto_uso_barra_sin_llamadas_es_none() {
    assert_eq!(crate::tui::render::texto_uso_barra(&UsoTurno::default()), None);
}

#[test]
fn texto_uso_barra_incluye_cache_cuando_hay() {
    let mut uso = UsoTurno::default();
    uso.sumar(1000, 200);
    uso.sumar_cache(900);
    assert_eq!(
        crate::tui::render::texto_uso_barra(&uso).as_deref(),
        Some("1000 tok ↑ / 200 tok ↓ · 90 % caché · 1 llam.")
    );
}

#[test]
fn texto_uso_barra_sin_cache_no_muestra_porcentaje() {
    let mut uso = UsoTurno::default();
    uso.sumar(1000, 200);
    assert_eq!(
        crate::tui::render::texto_uso_barra(&uso).as_deref(),
        Some("1000 tok ↑ / 200 tok ↓ · 1 llam.")
    );
}

#[test]
fn barra_muestra_uso_y_cache_sin_truncar_en_80() {
    let mut ui = UiEstado::nuevo();
    ui.uso.sumar(12345, 678);
    ui.uso.sumar_cache(11234);
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(
        pantalla.contains("12345 tok ↑ / 678 tok ↓ · 91 % caché · 1 llam."),
        "pantalla: {pantalla}"
    );
    assert!(!pantalla.contains("Enter enviar"), "la ayuda no debe tapar el uso: {pantalla}");
}

#[test]
fn barra_sin_uso_muestra_ayuda() {
    let mut ui = UiEstado::nuevo();
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("Enter enviar"), "pantalla: {pantalla}");
}

#[test]
fn barra_con_estado_anexa_uso_solo_si_cabe() {
    let mut ui = UiEstado::nuevo();
    ui.uso.sumar(1000, 200);
    let corto = pantalla_80x24(&mut ui, "[pensando] x");
    assert!(corto.contains("[pensando] x  ·  1000 tok ↑"), "pantalla: {corto}");
    let largo = "[pensando] ".to_string() + &"y".repeat(60);
    let pantalla = pantalla_80x24(&mut ui, &largo);
    assert!(pantalla.contains("[pensando] y"), "pantalla: {pantalla}");
    assert!(!pantalla.contains("tok ↑"), "el uso no cabe y no debe cortarse: {pantalla}");
}

#[test]
fn evento_usage_cache_suma_al_uso() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::UsoCache(900));
    assert_eq!(ui.uso.tokens_cache, 900);
    assert_eq!(ui.uso.llamadas, 0);
}

#[test]
fn relevar_evento_mapea_usage_cache() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::worker::relevar_evento(&tx, &AgenteEvento::UsageCache { tokens_cache: 900 });
    assert!(matches!(rx.try_recv(), Ok(EventoTui::UsoCache(900))));
}

#[test]
fn fin_turno_limpia_pensando_pero_no_el_error() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    ui.estado = "[pensando] algo".into();
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::FinTurno);
    assert!(ui.estado.is_empty(), "estado: {}", ui.estado);
    ui.estado = "✗ fallo".into();
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::FinTurno);
    assert_eq!(ui.estado, "✗ fallo");
}

/// [V63] Contexto mínimo de comandos `/` para los tests: sin harness ni
/// comandos personalizados, con la sesión y las opciones que pase el test.
fn ctx_comando<'a>(
    tx: &'a tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &'a mut crate::tui::comandos::SesionTui,
    opciones: &'a mut OpcionesRun,
    workspace: &'a Option<std::path::PathBuf>,
) -> crate::tui::comandos::CtxComando<'a> {
    crate::tui::comandos::CtxComando {
        tx,
        sesion,
        comandos: &[],
        workspace,
        harness: None,
        opciones,
    }
}

#[test]
fn manejar_comando_ayuda_envia_aviso() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/ayuda", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    match rx.try_recv() {
        Ok(EventoTui::Aviso(t)) => {
            assert!(t.contains("/salir"), "ayuda: {t}");
            assert!(t.contains("/export [archivo]"), "ayuda: {t}");
            assert!(t.contains("Ctrl+P paleta"), "ayuda: {t}");
            assert!(t.contains("Ctrl+G inicio"), "ayuda: {t}");
            assert!(t.contains("/modo"), "ayuda: {t}");
            assert!(t.contains("/plan aprobar"), "ayuda: {t}");
            assert!(t.contains("/undo"), "ayuda: {t}");
            assert!(t.contains("/compactar"), "ayuda: {t}");
        }
        _ => panic!("no llegó EventoTui::Aviso"),
    }
}

#[test]
fn ayuda_se_pinta_como_bloque_completo_en_80() {
    let mut ui = UiEstado::nuevo();
    ui.push_aviso(crate::tui::paleta::AYUDA_TUI.to_string());
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("aviso"), "pantalla: {pantalla}");
    assert!(pantalla.contains("/salir"), "pantalla: {pantalla}");
    assert!(pantalla.contains("/export [archivo]"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+P paleta"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+G inicio"), "pantalla: {pantalla}");
    assert!(
        pantalla.contains("Esc interrumpe (o sale)"),
        "pantalla: {pantalla}"
    );
    assert!(pantalla.contains("Ctrl+C sale"), "pantalla: {pantalla}");
}

#[test]
fn aviso_no_se_mezcla_con_el_siguiente_asistente() {
    let mut ui = UiEstado::nuevo();
    ui.push_aviso("ayuda".into());
    ui.push_token("hola");
    assert_eq!(ui.mensajes.len(), 2);
    assert!(matches!(ui.mensajes[0].rol, Rol::Aviso));
    assert!(matches!(ui.mensajes[1].rol, Rol::Asistente));
    assert_eq!(ui.mensajes[1].cuerpo, "hola");
}

#[test]
fn aplicar_evento_aviso_lo_agrega_al_historial() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::Aviso("hola".into()));
    assert_eq!(ui.mensajes.len(), 1);
    assert!(matches!(ui.mensajes[0].rol, Rol::Aviso));
    assert_eq!(ui.mensajes[0].cuerpo, "hola");
}

#[test]
fn manejar_comando_nuevo_limpia_y_avisa() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let antes = sesion.conversacion_id;
    sesion.transcripcion = vec![ItemExport::usuario("hola".into())];
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/nuevo", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::NuevaConversacion));
    assert_ne!(sesion.conversacion_id, antes);
    assert!(sesion.transcripcion.is_empty());
    assert!(matches!(rx.try_recv(), Ok(EventoTui::NuevaConversacion)));
    match rx.try_recv() {
        Ok(EventoTui::Aviso(t)) => assert!(t.contains("conversación nueva"), "aviso: {t}"),
        _ => panic!("no llegó el aviso de conversación nueva"),
    }
}

#[test]
fn nueva_conversacion_limpia_mensajes_y_cache() {
    let mut ui = UiEstado::nuevo();
    ui.push_usuario("arregla el bug".into());
    ui.push_asistente();
    ui.push_token("listo");
    let _ = a_lineas(&mut ui, 40);
    assert!(!ui.cache_filas.filas.is_empty());
    ui.scroll_arriba(5);
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::NuevaConversacion);
    assert!(ui.mensajes.is_empty());
    assert!(ui.cache_filas.filas.is_empty());
    assert!(ui.siguiendo_final);
    assert_eq!(ui.scroll_manual, 0);
}

#[test]
fn dibujar_tras_nuevo_muestra_aviso_y_no_lo_viejo() {
    let mut ui = UiEstado::nuevo();
    ui.push_usuario("arregla el bug".into());
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::NuevaConversacion);
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Aviso("conversación nueva (el agente ya no recuerda lo anterior)".into()),
    );
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("conversación nueva"), "pantalla: {pantalla}");
    assert!(!pantalla.contains("arregla el bug"), "la conversación vieja no debe quedar: {pantalla}");
}

#[test]
fn recortar_ancho_respeta_el_ancho_y_utf8() {
    let r = crate::tui::texto::recortar_ancho("hola mundo", 6);
    assert_eq!(r, "hola …");
    assert_eq!(UnicodeWidthStr::width(r.as_str()), 6);
    assert_eq!(crate::tui::texto::recortar_ancho("café", 10), "café");
    assert_eq!(crate::tui::texto::recortar_ancho("café", 0), "");
    assert_eq!(crate::tui::texto::recortar_ancho("café", 3), "ca…");
}

#[test]
fn cabecera_larga_conserva_el_final_de_la_ruta_y_el_indicador() {
    let cab = "glory-harness · opencode-go/hy4-flash · C:\\trabajo\\OneDrive\\Documentos\\area-trabajo\\glory-harness";
    let visible = crate::tui::texto::texto_cabecera(cab, 80, true);
    assert!(
        UnicodeWidthStr::width(visible.as_str()) <= 74,
        "visible: {visible}"
    );
    assert!(
        visible.ends_with("…\\area-trabajo\\glory-harness"),
        "visible: {visible}"
    );
    assert!(
        visible.starts_with("glory-harness · opencode-go/hy4-flash · "),
        "visible: {visible}"
    );
    let sin = crate::tui::texto::texto_cabecera(cab, 80, false);
    assert!(UnicodeWidthStr::width(sin.as_str()) <= 77, "sin: {sin}");
}

#[test]
fn cabecera_corta_no_se_toca() {
    let cab = "glory-harness · opencode-go/hy4-flash · /tmp/ws-demo";
    assert_eq!(crate::tui::texto::texto_cabecera(cab, 80, true), cab);
}

#[test]
fn dibujar_cabecera_larga_mantiene_el_indicador_en_80() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiEstado::nuevo();
    ui.ocupado = true;
    /* [V63] Cabecera real: `modelo · ruta` (el logo `gh` y el badge del modo
     * los añade la cabecera). */
    let cab = "opencode-go/hy4-flash · C:\\trabajo\\OneDrive\\Documentos\\area-trabajo\\glory-harness";
    terminal
        .draw(|f| crate::tui::render::dibujar(f, &mut ui, cab, ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    let fila0: String = (0u16..80u16)
        .map(|x| buf.cell((x, 0)).map(|c| c.symbol()).unwrap_or(" "))
        .collect();
    assert!(fila0.contains("▍"), "indicador fuera de pantalla: {fila0}");
    assert!(
        fila0.contains('…') && fila0.contains("area-trabajo\\glory-harness"),
        "la ruta se acorta conservando el final: {fila0}"
    );
    assert!(fila0.trim_end().ends_with('▍'), "fila0: {fila0}");
}

#[test]
fn barra_ayuda_cabe_en_80() {
    let mut ui = UiEstado::nuevo();
    let pantalla = pantalla_80x24(&mut ui, "");
    let barra = pantalla.lines().last().unwrap_or("");
    assert!(
        barra.trim_end().ends_with("PgUp/PgDn · Esc sale"),
        "barra: {barra:?}"
    );
    let larga = crate::tui::render::ayuda_barra(120);
    assert!(
        larga.contains("rueda scroll · Esc interrumpe/sale"),
        "larga: {larga}"
    );
    assert!(UnicodeWidthStr::width(larga.as_str()) <= 120);
    let completa = crate::tui::render::ayuda_barra(140);
    assert!(
        completa.contains("nueva línea") && completa.contains("Ctrl+C sale"),
        "completa: {completa}"
    );
    assert!(UnicodeWidthStr::width(completa.as_str()) <= 140);
}

#[test]
fn barra_estado_largo_se_recorta_con_puntos() {
    let mut ui = UiEstado::nuevo();
    let largo = "[pensando] ".to_string() + &"y".repeat(100);
    let pantalla = pantalla_80x24(&mut ui, &largo);
    let barra = pantalla.lines().last().unwrap_or("");
    assert!(barra.trim_end().ends_with('…'), "barra: {barra:?}");
    assert!(UnicodeWidthStr::width(barra) <= 80);
}

#[test]
fn error_se_pinta_como_bloque_y_quita_asistente_vacio() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::MensajeUsuario("hola".into()),
    );
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::EmpiezaTurno);
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Error(
            "el turno falló: No se pudo contactar un modelo IA disponible: No hay API key configurada"
                .into(),
        ),
    );
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::FinTurno);
    assert_eq!(ui.mensajes.len(), 2);
    assert!(matches!(ui.mensajes[1].rol, Rol::Error));
    assert!(ui.estado.is_empty(), "estado: {}", ui.estado);
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("✗ error"), "pantalla: {pantalla}");
    assert!(pantalla.contains("No hay API"), "pantalla: {pantalla}");
    assert!(pantalla.contains("key configurada"), "pantalla: {pantalla}");
    assert!(
        !pantalla.contains("asistente ·"),
        "no debe quedar un asistente vacío: {pantalla}"
    );
}

#[test]
fn error_tras_tokens_conserva_el_asistente() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::EmpiezaTurno);
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Token("parcial".into()),
    );
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Error("cortado".into()),
    );
    assert_eq!(ui.mensajes.len(), 2);
    assert!(matches!(ui.mensajes[0].rol, Rol::Asistente));
    assert_eq!(ui.mensajes[0].cuerpo, "parcial");
    assert!(matches!(ui.mensajes[1].rol, Rol::Error));
}

#[test]
fn delete_borra_el_caracter_del_cursor() {
    let mut ui = UiEstado::nuevo();
    for c in "café".chars() {
        ui.insertar(c);
    }
    ui.cursor = 3;
    ui.borrar_adelante();
    assert_eq!(ui.entrada, "caf");
    assert_eq!(ui.cursor, 3);
    ui.borrar_adelante();
    assert_eq!(ui.entrada, "caf");
}

#[tokio::test]
async fn tecla_delete_borra_adelante() {
    let mut ui = UiEstado::nuevo();
    for c in "hola".chars() {
        ui.insertar(c);
    }
    ui.cursor = 1;
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let k = crossterm::event::KeyEvent::new(KeyCode::Delete, KeyModifiers::NONE);
    let sigue =
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, k).await;
    assert!(sigue);
    assert_eq!(ui.entrada, "hla");
    assert_eq!(ui.cursor, 1);
}

#[test]
fn pegar_multilinea_conserva_saltos_y_respeta_cursor() {
    let mut ui = UiEstado::nuevo();
    for c in "hola mundo".chars() {
        ui.insertar(c);
    }
    ui.cursor = 5;
    ui.pegar("uno\r\ndos\ttres");
    assert_eq!(ui.entrada, "hola uno\ndos tresmundo");
    assert_eq!(ui.cursor, 5 + "uno\ndos tres".chars().count());
    ui.pegar("");
    assert_eq!(ui.entrada, "hola uno\ndos tresmundo");
}

#[tokio::test]
async fn evento_paste_inserta_en_la_entrada() {
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let sigue = crate::tui::bucle::atender_evento(
        Event::Paste("linea uno\nlinea dos".into()),
        &mut ui,
        &mut historial,
        &mut idx,
        &tx,
        &txc,
    )
    .await;
    assert!(sigue);
    assert_eq!(ui.entrada, "linea uno\nlinea dos");
}

#[tokio::test]
async fn ctrl_j_inserta_salto_de_linea() {
    let mut ui = UiEstado::nuevo();
    for c in "uno".chars() {
        ui.insertar(c);
    }
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let k = crossterm::event::KeyEvent::new(KeyCode::Char('j'), KeyModifiers::CONTROL);
    let sigue =
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, k).await;
    assert!(sigue);
    assert_eq!(ui.entrada, "uno\n");
    assert_eq!(ui.cursor, 4);
    for c in "dos".chars() {
        ui.insertar(c);
    }
    assert_eq!(ui.entrada, "uno\ndos");
}

#[tokio::test]
async fn shift_enter_inserta_salto_y_enter_envia() {
    let mut ui = UiEstado::nuevo();
    for c in "uno".chars() {
        ui.insertar(c);
    }
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(2);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let k = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::SHIFT);
    assert!(
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, k).await
    );
    assert_eq!(ui.entrada, "uno\n");
    for c in "dos".chars() {
        ui.insertar(c);
    }
    let k = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert!(
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, k).await
    );
    assert_eq!(ui.entrada, "");
    assert_eq!(rx.recv().await.as_deref(), Some("uno\ndos"));
}

#[tokio::test]
async fn up_down_mueven_entre_lineas_y_luego_historial() {
    let mut ui = UiEstado::nuevo();
    ui.ancho_entrada = 40;
    ui.entrada = "uno\ndos".into();
    ui.cursor = 6; // dentro de "dos" (columna 2)
    let mut historial: Vec<String> = vec!["previo".into()];
    let mut idx = 1;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let up = crossterm::event::KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, up).await);
    assert_eq!(ui.cursor, 2, "↑ debe bajar a la fila anterior en la misma columna");
    assert_eq!(ui.entrada, "uno\ndos");
    // Otra vez arriba: ya en la primera fila → historial.
    let up = crossterm::event::KeyEvent::new(KeyCode::Up, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, up).await);
    assert_eq!(ui.entrada, "previo");
    // Abajo en una sola línea: historial abajo (vuelve a vacío).
    let down = crossterm::event::KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, down).await);
    assert_eq!(ui.entrada, "");
}

#[tokio::test]
async fn home_end_van_al_inicio_y_fin_de_la_linea() {
    let mut ui = UiEstado::nuevo();
    ui.entrada = "uno\ndos".into();
    ui.cursor = 6;
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let home = crossterm::event::KeyEvent::new(KeyCode::Home, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, home).await);
    assert_eq!(ui.cursor, 4);
    let end = crossterm::event::KeyEvent::new(KeyCode::End, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, end).await);
    assert_eq!(ui.cursor, 7);
    ui.cursor = 1;
    let home = crossterm::event::KeyEvent::new(KeyCode::Home, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, home).await);
    assert_eq!(ui.cursor, 0);
    let end = crossterm::event::KeyEvent::new(KeyCode::End, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, end).await);
    assert_eq!(ui.cursor, 3);
}

#[tokio::test]
async fn esc_con_turno_en_curso_cancela_sin_salir() {
    let mut ui = UiEstado::nuevo();
    ui.ocupado = true;
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, mut rxc) = tokio::sync::mpsc::channel::<()>(1);
    let esc = crossterm::event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    let sigue =
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, esc).await;
    assert!(sigue, "Esc con turno en curso no debe salir");
    assert_eq!(rxc.try_recv(), Ok(()), "Esc debe enviar la señal de cancelación");
    assert_eq!(ui.estado, "cancelando el turno…");
}

#[tokio::test]
async fn esc_sin_turno_sale() {
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, _rx) = tokio::sync::mpsc::channel::<String>(1);
    let (txc, mut rxc) = tokio::sync::mpsc::channel::<()>(1);
    let esc = crossterm::event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    let sigue =
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, esc).await;
    assert!(!sigue, "Esc sin turno debe salir");
    assert!(rxc.try_recv().is_err(), "sin turno no se envía cancelación");
}

#[test]
fn fin_turno_limpia_estado_cancelando() {
    let mut ui = UiEstado::nuevo();
    ui.ocupado = true;
    ui.estado = "cancelando el turno…".into();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::FinTurno);
    assert!(!ui.ocupado);
    assert!(ui.estado.is_empty(), "estado: {:?}", ui.estado);
}

#[test]
fn paleta_muestra_pie_de_teclas() {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    let backend = TestBackend::new(80, 24);
    let mut terminal = Terminal::new(backend).unwrap();
    let mut ui = UiEstado::nuevo();
    ui.abrir_paleta();
    terminal
        .draw(|f| crate::tui::render::dibujar(f, &mut ui, "cabecera", ""))
        .unwrap();
    let buf = terminal.backend().buffer();
    let pantalla: String = (0u16..24u16)
        .map(|y| {
            (0u16..80u16)
                .map(|x| buf.cell((x, y)).map(|c| c.symbol()).unwrap_or(" "))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        pantalla.contains("↑↓ mover · Enter ejecutar · Esc cerrar"),
        "pantalla: {pantalla}"
    );
}

/// Lee la petición HTTP completa (cabeceras + cuerpo según Content-Length)
/// del mock SSE local para responder cuando el cliente ya terminó de enviar.
async fn leer_peticion(sock: &mut tokio::net::TcpStream) {
    use tokio::io::AsyncReadExt;
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let mut total: Option<usize> = None;
    loop {
        let Ok(n) = sock.read(&mut tmp).await else { return };
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&tmp[..n]);
        if total.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let cabeceras = String::from_utf8_lossy(&buf[..pos]).to_ascii_lowercase();
                let largo = cabeceras
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                total = Some(pos + 4 + largo);
            }
        }
        if total.is_some_and(|t| buf.len() >= t) || buf.len() > 4 * 1024 * 1024 {
            return;
        }
    }
}

/// [V60] Cancelación real de un turno en curso: con un stream LLM lento
/// (mock SSE local), la señal de cancelación (Esc en la TUI) corta el
/// stream, devuelve `cancelado: true` con el texto parcial y el turno
/// termina sin esperar a que el proveedor agote los tokens.
#[tokio::test]
async fn cancelar_turno_en_curso_corta_el_stream_lento() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tokio::io::AsyncWriteExt;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock SSE");
    let addr = listener.local_addr().expect("addr mock");
    let enviados = Arc::new(AtomicUsize::new(0));
    let enviados_srv = Arc::clone(&enviados);
    let servidor = tokio::spawn(async move {
        while let Ok((mut sock, _)) = listener.accept().await {
            let enviados = Arc::clone(&enviados_srv);
            tokio::spawn(async move {
                leer_peticion(&mut sock).await;
                let cabecera = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
                if sock.write_all(cabecera.as_bytes()).await.is_err() {
                    return;
                }
                for i in 0..40 {
                    let ev = format!(
                        "data: {{\"choices\":[{{\"delta\":{{\"content\":\"tok{i} \"}}}}]}}\n\n"
                    );
                    if sock.write_all(ev.as_bytes()).await.is_err() {
                        break;
                    }
                    enviados.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            });
        }
    });

    std::env::set_var(
        "GLORY_URL_OPENCODE_GO",
        format!("http://{addr}/v1/chat/completions"),
    );
    std::env::set_var("OPENCODE_GO_API_KEY", "test");
    let harness = crate::construir_harness_con(
        &OpcionesRun {
            provider: Some("opencode-go".into()),
            modelo: Some("hy4-flash".into()),
            razonamiento: Some("none".into()),
            dir: Some(std::env::temp_dir()),
            ..OpcionesRun::default()
        },
        Arc::new(crate::PersistenciaMemoria::nuevo()),
        Arc::new(crate::ProgramadorMemoria::nuevo()),
        Uuid::new_v4(),
    );
    let runtime = Arc::clone(&harness.runtime);
    let user_id = harness.user_id;
    let (tx_cancelar, rx_cancelar) = tokio::sync::mpsc::channel::<()>(1);
    /* [V79] Espera al primer `Token` ya consumido por el turno (no solo a que
     * el mock lo escriba en el socket): cancelar antes dejaba `texto` vacío y
     * hacía fallar el test por carrera. */
    let tokens_vistos = Arc::new(AtomicUsize::new(0));
    let tokens_consumidor = Arc::clone(&tokens_vistos);
    let turno = tokio::spawn(async move {
        let mut rx = rx_cancelar;
        crate::procesar_turno_cancelable(
            runtime,
            user_id,
            Uuid::new_v4(),
            Vec::new(),
            "hola".into(),
            &mut rx,
            move |evento| {
                if matches!(evento, AgenteEvento::Token { .. }) {
                    tokens_consumidor.fetch_add(1, Ordering::SeqCst);
                }
            },
        )
        .await
    });

    let espera = Instant::now();
    while tokens_vistos.load(Ordering::SeqCst) == 0 {
        assert!(
            espera.elapsed() < Duration::from_secs(10),
            "el turno no arrancó"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let inicio_cancel = Instant::now();
    tx_cancelar.send(()).await.expect("señal de cancelación");
    let res = tokio::time::timeout(Duration::from_secs(5), turno)
        .await
        .expect("el turno debe terminar tras cancelar")
        .expect("join del turno")
        .expect("el turno cancelado no es un error");
    let transcurrido = inicio_cancel.elapsed();
    assert!(res.cancelado, "el resultado debe marcar cancelado");
    assert!(res.texto.contains("tok0"), "texto parcial: {:?}", res.texto);
    assert!(
        !res.texto.contains("tok39"),
        "no debe consumir el stream completo: {:?}",
        res.texto
    );
    assert!(
        transcurrido < Duration::from_secs(3),
        "la cancelación tardó {transcurrido:?}"
    );
    assert!(
        enviados.load(Ordering::SeqCst) < 40,
        "el stream debió cortarse antes de agotarse"
    );
    servidor.abort();
    std::env::remove_var("GLORY_URL_OPENCODE_GO");
    std::env::remove_var("OPENCODE_GO_API_KEY");
}

/* [V63] Modo visible en la TUI (`/modo`, `Tab`, badge), rama git, `%` de
 * contexto, `/plan` y `/undo`: pruebas de la capa UI/worker sin red. */

#[test]
fn siguiente_modo_cicla_y_vuelve() {
    use crate::tui::comandos::siguiente_modo;
    assert_eq!(siguiente_modo("predeterminado", true), "plan");
    assert_eq!(siguiente_modo("plan", true), "autonomo");
    assert_eq!(siguiente_modo("autonomo", true), "predeterminado");
    assert_eq!(siguiente_modo("predeterminado", false), "autonomo");
    assert_eq!(siguiente_modo("autonomo", false), "plan");
    // Un modo fuera del ciclo (p. ej. `meta` de `--modo`) arranca por un extremo.
    assert_eq!(siguiente_modo("meta", true), "predeterminado");
    assert_eq!(siguiente_modo("meta", false), "autonomo");
}

#[tokio::test]
async fn tab_alterna_modo_y_avisa_al_worker() {
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let tab = crossterm::event::KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
    assert!(
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, tab).await
    );
    assert_eq!(ui.modo, "plan");
    assert_eq!(rx.recv().await.as_deref(), Some("/modo plan"));
    let tab = crossterm::event::KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
    assert!(
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, tab).await
    );
    assert_eq!(ui.modo, "autonomo");
    assert_eq!(rx.recv().await.as_deref(), Some("/modo autonomo"));
    // Shift+Tab retrocede en el ciclo sin tocar la entrada escrita.
    ui.entrada = "borrador".into();
    let back = crossterm::event::KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT);
    assert!(
        crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, back)
            .await
    );
    assert_eq!(ui.modo, "plan");
    assert_eq!(rx.recv().await.as_deref(), Some("/modo plan"));
    assert_eq!(ui.entrada, "borrador", "Tab no debe tocar la entrada");
}

#[test]
fn comando_modo_sin_argumento_muestra_ayuda() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("plan".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modo", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    match rx.try_recv() {
        Ok(EventoTui::Aviso(t)) => {
            assert!(t.contains("modo actual: plan"), "aviso: {t}");
            assert!(t.contains("predeterminado · plan · autonomo"), "aviso: {t}");
            assert!(t.contains("Tab alterna"), "aviso: {t}");
        }
        _ => panic!("no llegó el aviso de /modo"),
    }
}

#[test]
fn comando_modo_cambia_y_confirma() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modo autonomo", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert_eq!(sesion.modo, "autonomo");
    assert_eq!(opciones.modo.as_deref(), Some("autonomo"));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Modo(m)) if m == "autonomo"));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.contains("modo: autonomo")));
}

#[test]
fn comando_modo_desconocido_no_cambia_el_modo() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("plan".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modo turbo", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert_eq!(sesion.modo, "plan");
    assert!(opciones.modo.is_none());
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.starts_with("✗ modo desconocido")));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Modo(m)) if m == "plan"));
}

#[test]
fn relevar_evento_contexto_detalle_da_porcentaje() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::worker::relevar_evento(
        &tx,
        &AgenteEvento::ContextoDetalle {
            max_ventana: 128_000,
            reserva_salida: 20_000,
            system_instrucciones: 200,
            definiciones_tools: 1_900,
            mensajes: 50,
            resultados_tools: 0,
            total_entrada: 2_150,
            ocupacion_pct: 2.0,
        },
    );
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Contexto(p)) if (p - 2.0).abs() < 0.01));
}

#[test]
fn aplicar_evento_modo_y_contexto_actualiza_ui() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Modo("autonomo".into()),
    );
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::Contexto(12.0),
    );
    assert_eq!(ui.modo, "autonomo");
    assert_eq!(ui.contexto_pct, Some(12.0));
}

#[test]
fn cabecera_muestra_badge_modo_git_y_contexto() {
    let mut ui = UiEstado::nuevo();
    ui.modo = "plan".into();
    ui.git = Some("main".into());
    ui.contexto_pct = Some(12.4);
    let pantalla = pantalla_80x24(&mut ui, "");
    let fila0 = pantalla.lines().next().unwrap_or("");
    assert!(fila0.contains("gh"), "fila0: {fila0}");
    assert!(fila0.contains(" PLAN "), "fila0: {fila0}");
    assert!(fila0.contains("cabecera"), "fila0: {fila0}");
    assert!(fila0.contains("git:main"), "fila0: {fila0}");
    assert!(fila0.contains("ctx 12%"), "fila0: {fila0}");
}

#[test]
fn spans_cabecera_no_excede_el_ancho_ni_pierde_el_indicador() {
    let mut ui = UiEstado::nuevo();
    ui.modo = "autonomo".into();
    ui.git = Some("main".into());
    ui.contexto_pct = Some(42.0);
    ui.ocupado = true;
    let cab = "opencode-go/hy4-flash · C:\\trabajo\\OneDrive\\Documentos\\area-trabajo\\glory-harness";
    for ancho in [120usize, 80, 60, 40, 20] {
        let spans = crate::tui::cabecera::spans_cabecera(&ui, cab, ancho);
        let total: usize = spans
            .iter()
            .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        assert!(total <= ancho, "ancho {ancho}: total {total}");
    }
    let spans = crate::tui::cabecera::spans_cabecera(&ui, cab, 80);
    let texto: String = spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(texto.ends_with("  ▍"), "texto: {texto:?}");
    assert!(texto.contains("AUTO"), "texto: {texto:?}");
    assert!(texto.contains("git:main"), "texto: {texto:?}");
    assert!(texto.contains("ctx 42%"), "texto: {texto:?}");
    // Con el modelo y la ruta largos, la ruta se acorta pero git y ctx caben.
    assert!(texto.contains("hy4-flash"), "texto: {texto:?}");
}

#[test]
fn prompt_lleva_el_badge_y_el_color_del_modo() {
    let mut ui = UiEstado::nuevo();
    ui.modo = "plan".into();
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("┌ PLAN "), "pantalla: {pantalla}");
    let mut ui = UiEstado::nuevo();
    ui.modo = "autonomo".into();
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("┌ AUTO "), "pantalla: {pantalla}");
}

#[test]
fn paleta_incluye_modo_plan_y_undo() {
    let nombres: Vec<&str> = crate::tui::paleta::COMANDOS_PALETA
        .iter()
        .map(|c| c.comando)
        .collect();
    for esperado in ["/ayuda", "/modo", "/plan", "/plan aprobar", "/plan descartar", "/undo", "/nuevo", "/export", "/compactar", "/tema", "/salir"] {
        assert!(nombres.contains(&esperado), "falta {esperado}: {nombres:?}");
    }
}

#[test]
fn comando_plan_sin_harness_avisa() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("plan".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/plan", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("no hay propuesta de plan")));
    let r = crate::tui::worker::manejar_comando_tui("/plan aprobar", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("no hay propuesta de plan")));
    let r = crate::tui::worker::manejar_comando_tui("/plan descartar", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("no hay propuesta de plan que descartar")));
}

#[test]
fn undo_sin_checkpoint_avisa_sin_error() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("plan".into());
    let mut opciones = OpcionesRun::default();
    let ws = Some(std::env::temp_dir());
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &ws);
    let r = crate::tui::worker::manejar_comando_tui("/undo", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("no hay checkpoint")));
}

/// [V68] InfoConversacion mínima para probar el selector de `/sesiones`.
fn conversacion_info(id: Uuid, titulo: &str, archivada: bool) -> crate::InfoConversacion {
    let ahora = chrono::Utc::now();
    crate::InfoConversacion {
        id,
        titulo: titulo.to_string(),
        archivada,
        creada_en: ahora,
        actualizada_en: ahora,
        workspace_id: None,
        workspace_nombre: None,
    }
}

#[test]
fn selector_modelos_incluye_catalogo_y_marca_actual() {
    let opciones = OpcionesRun::default();
    let sel = crate::tui::selector::selector_modelos(&opciones);
    assert_eq!(sel.titulo, "modelo");
    assert!(sel.opciones.len() >= 5, "catálogo: {}", sel.opciones.len());
    let activa = &sel.opciones[sel.idx];
    assert_eq!(activa.etiqueta, "opencode-go/hy4-flash");
    assert_eq!(activa.detalle, "actual");
    assert!(sel.opciones.iter().all(|o| o.comando.starts_with("/modelo ")));
    assert!(sel.opciones.iter().all(|o| !o.comando.contains("glory")));
}

#[test]
fn selector_razonamiento_marca_actual_y_default() {
    let sel = crate::tui::selector::selector_razonamiento(Some("medium"));
    assert_eq!(sel.opciones[sel.idx].etiqueta, "medium");
    assert_eq!(sel.opciones.last().map(|o| o.etiqueta.as_str()), Some("default"));
    let por_defecto = crate::tui::selector::selector_razonamiento(None);
    assert_eq!(por_defecto.opciones[por_defecto.idx].etiqueta, "default");
}

#[test]
fn comando_modelo_aplica_y_pide_razonamiento() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modelo deepseek deepseek-v4-flash", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(sesion.reconstruir_harness);
    assert_eq!(opciones.provider.as_deref(), Some("deepseek"));
    assert_eq!(opciones.modelo.as_deref(), Some("deepseek-v4-flash"));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Modelo(p, m)) if p == "deepseek" && m == "deepseek-v4-flash"));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.contains("modelo: deepseek/deepseek-v4-flash")));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Selector(s)) if s.titulo == "razonamiento"));
}

#[test]
fn comando_modelo_razonamiento_actualiza_opciones() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modelo razonamiento high", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert_eq!(opciones.razonamiento.as_deref(), Some("high"));
    assert!(sesion.reconstruir_harness);
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Razonamiento(Some(n))) if n == "high"));
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.contains("razonamiento: high")));
}

#[test]
fn comando_modelo_rechaza_modelo_fuera_del_catalogo() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let mut sesion = crate::tui::comandos::SesionTui::nueva("predeterminado".into());
    let mut opciones = OpcionesRun::default();
    let mut ctx = ctx_comando(&tx, &mut sesion, &mut opciones, &None);
    let r = crate::tui::worker::manejar_comando_tui("/modelo nadie inventado", &mut ctx);
    assert!(matches!(r, crate::tui::worker::ComandoTui::Descartar));
    assert!(!sesion.reconstruir_harness);
    assert!(opciones.provider.is_none());
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.starts_with("✗ modelo desconocido")));
}

#[test]
fn selector_modelo_pinta_opciones_y_navega() {
    let mut ui = UiEstado::nuevo();
    let opciones = OpcionesRun::default();
    ui.selector = Some(crate::tui::selector::selector_modelos(&opciones));
    let antes = ui.selector.as_ref().map(|s| s.idx).unwrap_or(0);
    ui.selector_arriba();
    assert_eq!(ui.selector.as_ref().map(|s| s.idx).unwrap_or(0), antes.saturating_sub(1));
    ui.selector_abajo();
    assert_eq!(ui.selector.as_ref().map(|s| s.idx).unwrap_or(0), antes);
    assert!(ui.comando_selector_actual().map(|c| c.starts_with("/modelo ")).unwrap_or(false));
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains(" modelo "), "pantalla: {pantalla}");
    assert!(pantalla.contains("opencode-go/hy4-flash"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Enter elegir"), "pantalla: {pantalla}");
}

#[test]
fn selector_de_sesiones_lista_nueva_y_marca_actual() {
    let actual = Uuid::new_v4();
    let otra = Uuid::new_v4();
    let lista = vec![
        conversacion_info(actual, "charla actual", false),
        conversacion_info(otra, "", true),
    ];
    let ops = crate::tui::selector::opciones_sesiones(&lista, actual);
    assert_eq!(ops.len(), 3);
    assert_eq!(ops[0].comando, "/nuevo");
    assert_eq!(ops[1].comando, format!("/sesiones {actual}"));
    assert!(ops[1].detalle.contains("actual"));
    assert_eq!(ops[2].etiqueta, "(sin título)");
    assert!(ops[2].detalle.contains("archivada"));
    let mut ui = UiEstado::nuevo();
    ui.selector = Some(SelectorTui {
        titulo: "sesiones".into(),
        opciones: ops,
        idx: 1,
    });
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("sesiones"), "pantalla: {pantalla}");
    assert!(pantalla.contains("charla actual"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Nueva conversación"), "pantalla: {pantalla}");
}

#[test]
fn tarjeta_aprobacion_pinta_preview_y_teclas() {
    let mut ui = UiEstado::nuevo();
    ui.aprobacion = Some(glory_harness_core::aprobacion::PeticionAprobacion::nueva(
        "p1",
        "file_write",
        serde_json::json!({"ruta": "src/main.rs", "diff": "+hola\n-mundo"}),
        "escritura:src/**",
    ));
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("permiso requerido"), "pantalla: {pantalla}");
    assert!(pantalla.contains("file_write"), "pantalla: {pantalla}");
    assert!(pantalla.contains("src/main.rs"), "pantalla: {pantalla}");
    assert!(pantalla.contains("+hola"), "pantalla: {pantalla}");
    assert!(pantalla.contains("[y]") && pantalla.contains("[a]") && pantalla.contains("[n]"), "pantalla: {pantalla}");
    assert!(pantalla.contains("[Esc]"), "pantalla: {pantalla}");
}

#[test]
fn preview_aprobacion_topa_filas_y_envuelve() {
    let largo = "x".repeat(400);
    let args = serde_json::json!({"comando": largo});
    let filas = crate::tui::popups::preview_aprobacion(&args, 30);
    assert!(filas.len() <= 8, "filas: {}", filas.len());
    assert!(filas.last().map(|f| f.starts_with('…')).unwrap_or(false), "filas: {filas:?}");
    let vacio = crate::tui::popups::preview_aprobacion(&serde_json::json!({}), 30);
    assert_eq!(vacio, vec!["(sin argumentos)".to_string()]);
}

#[tokio::test]
async fn teclas_de_aprobacion_responden_y_limpian_tarjeta() {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0usize;
    ui.aprobacion = Some(glory_harness_core::aprobacion::PeticionAprobacion::nueva(
        "p1",
        "file_write",
        serde_json::json!({}),
        "escritura:*",
    ));
    let y = crossterm::event::KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, y).await);
    assert!(ui.aprobacion.is_none());
    assert_eq!(rx.recv().await.as_deref(), Some("y"));

    ui.aprobacion = Some(glory_harness_core::aprobacion::PeticionAprobacion::nueva(
        "p2",
        "file_write",
        serde_json::json!({}),
        "escritura:*",
    ));
    let a = crossterm::event::KeyEvent::new(KeyCode::Char('a'), KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, a).await);
    assert_eq!(rx.recv().await.as_deref(), Some("siempre"));

    ui.aprobacion = Some(glory_harness_core::aprobacion::PeticionAprobacion::nueva(
        "p3",
        "file_write",
        serde_json::json!({}),
        "escritura:*",
    ));
    let n = crossterm::event::KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, n).await);
    assert_eq!(rx.recv().await.as_deref(), Some("n"));

    ui.aprobacion = Some(glory_harness_core::aprobacion::PeticionAprobacion::nueva(
        "p4",
        "file_write",
        serde_json::json!({}),
        "escritura:*",
    ));
    let esc = crossterm::event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, esc).await);
    assert!(ui.aprobacion.is_none());
    assert_eq!(rx.recv().await.as_deref(), Some(crate::tui::gate::CANCELAR_APROBACION));
}

#[tokio::test]
async fn teclas_de_selector_envian_comando_y_esc_cierra() {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(4);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0usize;
    ui.selector = Some(crate::tui::selector::selector_modelos(&OpcionesRun::default()));
    let enter = crossterm::event::KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, enter).await);
    assert!(ui.selector.is_none());
    let enviado = rx.recv().await.unwrap_or_default();
    assert_eq!(enviado, "/modelo opencode-go hy4-flash");

    ui.selector = Some(crate::tui::selector::selector_razonamiento(None));
    let esc = crossterm::event::KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
    assert!(crate::tui::teclado::manejar_tecla(&mut ui, &mut historial, &mut idx, &tx, &txc, esc).await);
    assert!(ui.selector.is_none());
    assert!(rx.try_recv().is_err());
}

#[test]
fn cargar_conversacion_reemplaza_bloques_y_cabecera_usa_modelo_y_rz() {
    let mut ui = UiEstado::nuevo();
    let mut historial: Vec<String> = Vec::new();
    let mut idx = 0usize;
    let bloques = vec![
        Bloque { rol: Rol::Usuario, cuerpo: "hola".into(), razonamiento: String::new(), tools: Vec::new() },
        Bloque { rol: Rol::Asistente, cuerpo: "buenas".into(), razonamiento: String::new(), tools: Vec::new() },
    ];
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::CargarConversacion(bloques));
    assert_eq!(ui.mensajes.len(), 2);
    assert!(ui.siguiendo_final);
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::Modelo("deepseek".into(), "deepseek-v4-flash".into()));
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::Razonamiento(Some("high".into())));
    let spans = crate::tui::cabecera::spans_cabecera(&ui, "opencode-go/hy4-flash · C:/ws", 120);
    let texto: String = spans.iter().map(|s| s.content.as_ref()).collect();
    assert!(texto.contains("deepseek/deepseek-v4-flash · C:/ws"), "cabecera: {texto}");
    assert!(texto.contains("rz:high"), "cabecera: {texto}");
}

// ---------- [V71] TUI-3: jerarquía visual OpenCode ----------

#[test]
fn bienvenida_muestra_workspace_git_modo_modelo_y_atajos() {
    let mut ui = UiEstado::nuevo();
    ui.workspace = Some("C:\\ws\\glory-harness".into());
    ui.git = Some("main".into());
    ui.modo = "plan".into();
    ui.modelo = Some("opencode-go/hy4-flash".into());
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("glory-harness"), "pantalla: {pantalla}");
    assert!(pantalla.contains("workspace"), "pantalla: {pantalla}");
    assert!(pantalla.contains("main"), "pantalla: {pantalla}");
    assert!(pantalla.contains("PLAN"), "pantalla: {pantalla}");
    assert!(pantalla.contains("propone cambios"), "pantalla: {pantalla}");
    assert!(pantalla.contains("opencode-go/hy4-flash"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+R razonamiento"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+D diffs"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+B panel"), "pantalla: {pantalla}");
    assert!(pantalla.contains("Ctrl+T pestaña"), "pantalla: {pantalla}");
}

#[test]
fn razonamiento_se_pliega_y_despliega() {
    let mut ui = UiEstado::nuevo();
    ui.push_asistente();
    ui.push_razonamiento("pienso uno\npienso dos");
    ui.push_token("respuesta");
    let bloque = ui.mensajes.last().unwrap();
    assert_eq!(bloque.razonamiento, "pienso uno\npienso dos");
    let plegado: Vec<String> = crate::tui::bloques::filas_de_bloque(bloque, 60, false, false, false, DetalleNivel::Compacto)
        .iter()
        .map(|l| l.to_string())
        .collect();
    assert!(
        plegado.iter().any(|t| t.contains("↳ razonamiento · 2 líneas (Ctrl+R)")),
        "plegado: {plegado:?}"
    );
    assert!(!plegado.iter().any(|t| t.contains("pienso uno")), "plegado: {plegado:?}");
    let abierto: Vec<String> = crate::tui::bloques::filas_de_bloque(bloque, 60, false, true, false, DetalleNivel::Compacto)
        .iter()
        .map(|l| l.to_string())
        .collect();
    assert!(abierto.iter().any(|t| t.contains("┊ pienso uno")), "abierto: {abierto:?}");
    assert!(abierto.iter().any(|t| t.contains("┊ pienso dos")), "abierto: {abierto:?}");
    for f in crate::tui::bloques::filas_de_bloque(bloque, 30, false, true, false, DetalleNivel::Compacto) {
        let ancho: usize = f
            .spans
            .iter()
            .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        assert!(ancho <= 30, "fila excede ancho {ancho}: {f:?}");
    }
}

#[test]
fn tools_agrupadas_en_tarjeta_y_diff_plegable() {
    let mut ui = UiEstado::nuevo();
    ui.push_asistente();
    ui.tool_inicio("file_read".into(), None);
    ui.tool_fin("file_read", true, Some("120 líneas".into()), None, None);
    ui.tool_inicio("file_patch".into(), None);
    ui.tool_fin(
        "file_patch",
        true,
        Some("1 archivo".into()),
        Some("@@ -1 +1 @@\n-viejo\n+nuevo".into()), None
    );
    let bloque = ui.mensajes.last().unwrap();
    let filas = filas_de_tools(&bloque.tools, 50, false, DetalleNivel::Compacto);
    let textos: Vec<String> = filas.iter().map(|f| f.to_string()).collect();
    assert!(textos[0].contains("┌ herramientas · 2 · 2 ✓"), "vino: {textos:?}");
    assert!(textos[1].starts_with("  │ ✓ file_read 120 líneas"), "vino: {textos:?}");
    assert!(textos.iter().any(|t| t.contains("↳ diff +1 −1 (Ctrl+D)")), "vino: {textos:?}");
    assert!(!textos.iter().any(|t| t.contains("-viejo")), "plegado: {textos:?}");
    assert!(textos.last().unwrap().contains("└ Ctrl+D ver diffs"), "vino: {textos:?}");
    for f in &filas {
        let ancho: usize = f
            .spans
            .iter()
            .map(|s| UnicodeWidthStr::width(s.content.as_ref()))
            .sum();
        assert!(ancho <= 50, "fila excede ancho {ancho}: {f:?}");
    }
    let abierto: Vec<String> = filas_de_tools(&bloque.tools, 50, true, DetalleNivel::Compacto)
        .iter()
        .map(|f| f.to_string())
        .collect();
    assert!(abierto.iter().any(|t| t.contains("-viejo")), "abierto: {abierto:?}");
    assert!(abierto.iter().any(|t| t.contains("+nuevo")), "abierto: {abierto:?}");
}

#[test]
fn panel_lateral_aparece_en_120_columnas_y_no_en_80() {
    let mut ui = UiEstado::nuevo();
    ui.workspace = Some("C:\\ws\\glory-harness".into());
    ui.contexto_pct = Some(42.0);
    ui.uso.sumar(1234, 56);
    ui.registrar_archivo("cli/src/ui/tui/render.rs".into());
    ui.push_usuario("hola".into());
    let ancha = pantalla_de(&mut ui, 130, 30, "");
    /* [V75] Panel con pestañas: la tira `Resumen │ Archivos │ Tools` y la
     * pestaña activa (Resumen: contexto y uso) se pintan desde 120 columnas. */
    assert!(
        ancha.contains("Resumen") && ancha.contains("Archivos") && ancha.contains("Tools"),
        "ancha: {ancha}"
    );
    assert!(ancha.contains("contexto") && ancha.contains("42%"), "ancha: {ancha}");
    assert!(!ancha.contains("archivos tocados (1)"), "Resumen no muestra archivos: {ancha}");
    let estrecha = pantalla_80x24(&mut ui, "");
    assert!(!estrecha.contains("Archivos"), "estrecha: {estrecha}");
    ui.alternar_panel();
    let apagado = pantalla_de(&mut ui, 130, 30, "");
    assert!(!apagado.contains("Archivos"), "apagado: {apagado}");
}

#[test]
fn panel_tabs_cambian_con_ctrl_t_y_muestran_archivos_y_tools() {
    let mut ui = UiEstado::nuevo();
    ui.contexto_pct = Some(42.0);
    ui.registrar_archivo("cli/src/ui/tui/panel.rs".into());
    ui.push_asistente();
    ui.tool_inicio("file_read".into(), None);
    ui.tool_fin("file_read", true, Some("120 líneas".into()), None, None);
    ui.tool_inicio("file_read".into(), None);
    ui.tool_fin("file_read", true, Some("80 líneas".into()), None, None);
    ui.tool_inicio("file_patch".into(), None);
    ui.tool_fin("file_patch", false, Some("falló".into()), None, None);
    let resumen = pantalla_de(&mut ui, 130, 30, "");
    assert!(resumen.contains("contexto"), "resumen: {resumen}");
    ui.siguiente_tab_panel();
    let archivos = pantalla_de(&mut ui, 130, 30, "");
    assert!(archivos.contains("archivos tocados (1)"), "archivos: {archivos}");
    assert!(archivos.contains("panel.rs"), "archivos: {archivos}");
    assert!(!archivos.contains("contexto"), "archivos sin resumen: {archivos}");
    ui.siguiente_tab_panel();
    let tools = pantalla_de(&mut ui, 130, 30, "");
    assert!(tools.contains("tools de la sesión (3)"), "tools: {tools}");
    assert!(tools.contains("file_read ×2 ✓2"), "tools: {tools}");
    assert!(tools.contains("file_patch ×1 ✗1"), "tools: {tools}");
    ui.siguiente_tab_panel();
    assert_eq!(ui.panel_tab, 0, "Ctrl+T vuelve a Resumen");
}

#[test]
fn aplicar_evento_razonamiento_y_ruta_registra_bloque_y_archivo() {
    let mut ui = UiEstado::nuevo();
    let mut historial = Vec::new();
    let mut idx = 0;
    crate::tui::bucle::aplicar_evento_tui(&mut ui, &mut historial, &mut idx, EventoTui::EmpiezaTurno);
    crate::tui::bucle::aplicar_evento_tui(
        &mut ui,
        &mut historial,
        &mut idx,
        EventoTui::RazonamientoTexto("primero\nsegundo".into()),
    );
    for _ in 0..2 {
        crate::tui::bucle::aplicar_evento_tui(
            &mut ui,
            &mut historial,
            &mut idx,
            EventoTui::ToolInicio {
                tool: "file_read".into(),
                ruta: Some("cli/src/main.rs".into()),
                argumentos: None,
            },
        );
    }
    assert_eq!(ui.mensajes.last().unwrap().razonamiento, "primero\nsegundo");
    assert_eq!(ui.archivos, vec!["cli/src/main.rs".to_string()]);
}

#[test]
fn relevar_evento_razonamiento_emite_bloque_y_pensando() {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::worker::relevar_evento(
        &tx,
        &AgenteEvento::Razonamiento { texto: "pensando algo\nmas".into() },
    );
    assert!(
        matches!(rx.try_recv(), Ok(EventoTui::RazonamientoTexto(t)) if t.contains("pensando algo"))
    );
    assert!(
        matches!(rx.try_recv(), Ok(EventoTui::Estado(e)) if e.starts_with("[pensando] pensando algo"))
    );
}

#[test]
fn ayuda_tui_cabe_en_16_lineas_y_78_columnas() {
    let lineas: Vec<&str> = crate::tui::paleta::AYUDA_TUI.lines().collect();
    assert!(lineas.len() <= 16, "líneas: {}", lineas.len());
    for l in &lineas {
        let ancho = UnicodeWidthStr::width(*l);
        assert!(ancho <= 78, "línea larga ({ancho}): {l}");
    }
}

#[test]
fn sugerencias_slash_filtran_y_completan() {
    use crate::tui::paleta::{sugerencias_para, COMANDOS_PALETA};
    assert_eq!(sugerencias_para("/").len(), COMANDOS_PALETA.len());
    let modo: Vec<&str> = sugerencias_para("/mod")
        .iter()
        .map(|&i| COMANDOS_PALETA[i].comando)
        .collect();
    assert!(modo.contains(&"/modo") && modo.contains(&"/modelo"), "modo: {modo:?}");
    let plan: Vec<&str> = sugerencias_para("/plan")
        .iter()
        .map(|&i| COMANDOS_PALETA[i].comando)
        .collect();
    assert!(plan.contains(&"/plan aprobar"), "plan: {plan:?}");
    assert!(sugerencias_para("/modelo deepseek").is_empty());
    assert!(sugerencias_para("hola").is_empty());
    assert!(sugerencias_para("").is_empty());
}

#[test]
fn sugerencias_navegan_completan_y_se_ocultan() {
    let mut ui = UiEstado::nuevo();
    for c in "/mo".chars() {
        ui.insertar(c);
    }
    let s = ui.sugerencias();
    assert!(s.len() >= 2, "sugerencias: {s:?}");
    ui.sugerencia_abajo(s.len());
    ui.sugerencia_arriba();
    assert_eq!(ui.sugerencia_idx, 0);
    let idx = s[0];
    ui.aplicar_sugerencia(idx);
    let cmd = crate::tui::paleta::COMANDOS_PALETA[idx].comando;
    assert!(
        ui.entrada == cmd || ui.entrada == format!("{cmd} "),
        "entrada: {:?}",
        ui.entrada
    );
    assert!(ui.sugerencias().is_empty(), "tras completar no hay sugerencias");
    ui.entrada.clear();
    ui.cursor = 0;
    ui.insertar('/');
    assert!(!ui.sugerencias().is_empty());
    ui.ocultar_sugerencias();
    assert!(ui.sugerencias().is_empty(), "Esc oculta");
    ui.insertar('a');
    assert!(!ui.sugerencias().is_empty(), "editar reactiva las sugerencias");
}

#[test]
fn sugerencias_se_pintan_encima_del_prompt_y_esc_las_oculta() {
    let mut ui = UiEstado::nuevo();
    ui.insertar('/');
    let pantalla = pantalla_80x24(&mut ui, "");
    assert!(pantalla.contains("sugerencias"), "pantalla: {pantalla}");
    assert!(
        pantalla.contains("/ayuda") && pantalla.contains("/tema"),
        "pantalla: {pantalla}"
    );
    ui.ocultar_sugerencias();
    let oculta = pantalla_80x24(&mut ui, "");
    assert!(!oculta.contains("sugerencias"), "oculta: {oculta}");
}

#[test]
fn temas_cambian_paleta_y_diff_usa_verde_y_rojo() {
    use crate::tui::paleta::{diff_agregado, diff_eliminado, tema_actual, tema_por_nombre, TEMAS};
    assert_eq!(TEMAS.len(), 3);
    let oscuro = tema_por_nombre("oscuro").expect("tema oscuro");
    let claro = tema_por_nombre("claro").expect("tema claro");
    assert_ne!(oscuro.fondo, claro.fondo);
    assert!(tema_por_nombre("inexistente").is_none());
    let Color::Rgb(r, g, b) = oscuro.diff_agregado else {
        panic!("diff agregado no es RGB");
    };
    assert!(g > r && g > b, "diff agregado debería ser verde: {r},{g},{b}");
    let Color::Rgb(r, g, b) = oscuro.diff_eliminado else {
        panic!("diff eliminado no es RGB");
    };
    assert!(r > g && r > b, "diff eliminado debería ser rojo: {r},{g},{b}");
    // El resumen plegado del diff pinta `+A` en verde y `−R` en rojo.
    let mut ui = UiEstado::nuevo();
    ui.push_asistente();
    ui.tool_inicio("file_patch".into(), None);
    ui.tool_fin("file_patch", true, None, Some("@@ -1 +1 @@\n-viejo\n+nuevo".into()), None);
    let bloque = ui.mensajes.last().unwrap();
    let filas = filas_de_tools(&bloque.tools, 60, false, DetalleNivel::Compacto);
    let resumen = filas
        .iter()
        .find(|f| f.to_string().contains("↳ diff"))
        .expect("fila de resumen de diff");
    let verde = resumen
        .spans
        .iter()
        .find(|s| s.content.contains("+1"))
        .expect("span +1");
    let rojo = resumen
        .spans
        .iter()
        .find(|s| s.content.contains("−1"))
        .expect("span −1");
    assert_eq!(verde.style.fg, Some(diff_agregado()));
    assert_eq!(rojo.style.fg, Some(diff_eliminado()));
    assert_ne!(verde.style.fg, rojo.style.fg);
    // `aplicar_tema` cambia el tema vigente, rechaza nombres raros y restaura.
    let _tema = TEMA_ENV_LOCK.blocking_lock();
    let antes = tema_actual().nombre;
    let otro = if antes == "claro" { "oscuro" } else { "claro" };
    assert_eq!(ui.aplicar_tema(otro).unwrap(), otro);
    assert_eq!(tema_actual().nombre, otro);
    assert!(ui.aplicar_tema("no-existe").is_err());
    assert_eq!(tema_actual().nombre, otro);
    assert_eq!(ui.aplicar_tema(antes).unwrap(), antes);
    assert_eq!(tema_actual().nombre, antes);
}

#[tokio::test]
async fn sugerencias_enter_ejecuta_y_tema_se_resuelve_en_la_ui() {
    use crossterm::event::KeyEvent;
    let _env = TEMA_ENV_LOCK.lock().await;
    let archivo_tema = std::env::temp_dir().join(format!("glory-tema-{}.txt", Uuid::new_v4()));
    let archivo_previo = std::env::var_os("GLORY_TEMA_ARCHIVO");
    std::env::set_var("GLORY_TEMA_ARCHIVO", &archivo_tema);
    let mut ui = UiEstado::nuevo();
    let mut hist: Vec<String> = Vec::new();
    let mut hidx = 0usize;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(8);
    let (txc, _rxc) = tokio::sync::mpsc::channel::<()>(1);
    for c in "/mod".chars() {
        ui.insertar(c);
    }
    // Tab completa `/modo ` (con espacio para argumentos).
    let k_tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE);
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, k_tab).await;
    assert_eq!(ui.entrada, "/modo ");
    // Enter con una sugerencia seleccionada envía el comando al worker.
    ui.entrada.clear();
    ui.cursor = 0;
    for c in "/pl".chars() {
        ui.insertar(c);
    }
    let k_enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, k_enter).await;
    assert_eq!(rx.try_recv().ok().as_deref(), Some("/plan"));
    // `/tema claro` se aplica en local sin llegar al worker; luego se restaura.
    let antes = crate::tui::paleta::tema_actual().nombre;
    ui.entrada = "/tema claro".into();
    ui.cursor = ui.entrada.chars().count();
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, k_enter).await;
    assert_eq!(crate::tui::paleta::tema_actual().nombre, "claro");
    assert!(ui.estado.contains("tema: claro"), "estado: {:?}", ui.estado);
    assert!(rx.try_recv().is_err(), "/tema no va al worker");
    assert_eq!(
        std::fs::read_to_string(&archivo_tema).expect("archivo de tema"),
        "claro\n"
    );
    ui.entrada = format!("/tema {antes}");
    ui.cursor = ui.entrada.chars().count();
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, k_enter).await;
    assert_eq!(crate::tui::paleta::tema_actual().nombre, antes);
    assert_eq!(
        std::fs::read_to_string(&archivo_tema).expect("archivo de tema"),
        format!("{antes}\n")
    );
    // Ctrl+T cambia la pestaña activa del panel lateral.
    let k_ctrl_t = KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL);
    crate::tui::teclado::manejar_tecla(&mut ui, &mut hist, &mut hidx, &tx, &txc, k_ctrl_t).await;
    assert_eq!(ui.panel_tab, 1);
    match archivo_previo {
        Some(v) => std::env::set_var("GLORY_TEMA_ARCHIVO", v),
        None => std::env::remove_var("GLORY_TEMA_ARCHIVO"),
    }
    let _ = std::fs::remove_file(&archivo_tema);
}

#[tokio::test]
async fn tema_persistido_se_restaura_al_iniciar() {
    use crate::tui::paleta;
    let _env = TEMA_ENV_LOCK.lock().await;
    let antes_tema = paleta::tema_actual().nombre;
    let previo_archivo = std::env::var_os("GLORY_TEMA_ARCHIVO");
    let previo_env = std::env::var_os("GLORY_TEMA");
    let archivo = std::env::temp_dir().join(format!("glory-tema-{}.txt", Uuid::new_v4()));
    std::env::set_var("GLORY_TEMA_ARCHIVO", &archivo);
    std::env::remove_var("GLORY_TEMA");
    assert_eq!(paleta::iniciar_tema(), "oscuro");
    paleta::guardar_tema("claro").expect("guardar tema");
    assert_eq!(std::fs::read_to_string(&archivo).expect("archivo tema"), "claro\n");
    assert_eq!(paleta::iniciar_tema(), "claro");
    assert_eq!(paleta::tema_actual().nombre, "claro");
    // `GLORY_TEMA` manda sobre el archivo, aunque sea inválido (→ oscuro).
    std::env::set_var("GLORY_TEMA", "contraste");
    assert_eq!(paleta::iniciar_tema(), "contraste");
    std::env::set_var("GLORY_TEMA", "inexistente");
    assert_eq!(paleta::iniciar_tema(), "oscuro");
    match previo_env {
        Some(v) => std::env::set_var("GLORY_TEMA", v),
        None => std::env::remove_var("GLORY_TEMA"),
    }
    match previo_archivo {
        Some(v) => std::env::set_var("GLORY_TEMA_ARCHIVO", v),
        None => std::env::remove_var("GLORY_TEMA_ARCHIVO"),
    }
    paleta::fijar_tema(antes_tema);
    let _ = std::fs::remove_file(&archivo);
}

// ---------- [V85] `/compactar` en la TUI ----------

#[tokio::test]
async fn compactar_en_tui_persiste_el_punto_y_el_turno_arranca_del_resumen() {
    use glory_harness_core::PersistenciaTurnos;
    let sqlite = Arc::new(crate::PersistenciaSqlite::en_memoria().expect("BD en memoria"));
    let user = Uuid::new_v4();
    let conv = sqlite
        .conversacion_crear(user, "prueba compactar")
        .expect("crear conversación");
    let base = chrono::Utc::now() - chrono::Duration::hours(1);
    for i in 0..60 {
        for (rol, contenido) in [
            (
                "user",
                format!(
                    "Revisa src/modulo_{i}.rs y corrige el aviso. {}",
                    "detalle ".repeat(60)
                ),
            ),
            (
                "assistant",
                format!(
                    "Ajusté src/modulo_{i}.rs y pasé las pruebas. {}",
                    "nota ".repeat(60)
                ),
            ),
        ] {
            sqlite
                .guardar_mensaje(&glory_harness_core::ports::MensajePersistido {
                    id: Uuid::new_v4(),
                    conversacion_id: conv,
                    rol: rol.into(),
                    contenido,
                    creado_en: base + chrono::Duration::seconds(i as i64),
                })
                .await
                .expect("sembrar mensaje");
        }
    }
    let mut harness = crate::construir_harness_con(
        &OpcionesRun::default(),
        sqlite.clone(),
        Arc::new(crate::ProgramadorMemoria::nuevo()),
        user,
    );
    harness.sqlite = Some(sqlite.clone());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::comandos::compactar_en_tui(
        &harness,
        conv,
        Some("prioriza los pendientes".into()),
        &tx,
    )
    .await;
    let punto = sqlite
        .conversacion_compactacion(user, conv)
        .expect("leer punto")
        .expect("punto persistido");
    assert!(!punto.resumen.trim().is_empty(), "resumen vacío");
    let mut aviso = String::new();
    let mut contexto = None;
    while let Ok(ev) = rx.try_recv() {
        match ev {
            EventoTui::Aviso(t) => aviso = t,
            EventoTui::Contexto(pct) => contexto = Some(pct),
            _ => {}
        }
    }
    assert!(aviso.contains("compactada"), "aviso: {aviso}");
    assert!(contexto.is_some_and(|p| p >= 0.0), "falta EventoTui::Contexto");
    let historial = crate::tui::comandos::historial_turno_tui(
        &harness.persistencia,
        harness.sqlite.as_deref(),
        user,
        conv,
    )
    .await
    .expect("historial");
    assert_eq!(historial.len(), 1, "solo el resumen debe viajar");
    assert_eq!(historial[0].role, "system");
    assert_eq!(historial[0].content.as_str().expect("texto"), punto.resumen);
    sqlite
        .guardar_mensaje(&glory_harness_core::ports::MensajePersistido {
            id: Uuid::new_v4(),
            conversacion_id: conv,
            rol: "user".into(),
            contenido: "sigue con el siguiente archivo".into(),
            creado_en: chrono::Utc::now(),
        })
        .await
        .expect("mensaje posterior");
    let siguiente = crate::tui::comandos::historial_turno_tui(
        &harness.persistencia,
        harness.sqlite.as_deref(),
        user,
        conv,
    )
    .await
    .expect("historial posterior");
    assert_eq!(siguiente.len(), 2);
    assert_eq!(siguiente[1].role, "user");
    assert!(siguiente[1]
        .content
        .as_str()
        .expect("texto")
        .contains("sigue con el siguiente archivo"));
}

#[tokio::test]
async fn compactar_en_tui_sin_material_avisa_y_no_persiste() {
    use glory_harness_core::PersistenciaTurnos;
    let sqlite = Arc::new(crate::PersistenciaSqlite::en_memoria().expect("BD en memoria"));
    let user = Uuid::new_v4();
    let conv = sqlite.conversacion_crear(user, "corta").expect("crear");
    sqlite
        .guardar_mensaje(&glory_harness_core::ports::MensajePersistido {
            id: Uuid::new_v4(),
            conversacion_id: conv,
            rol: "user".into(),
            contenido: "hola".into(),
            creado_en: chrono::Utc::now(),
        })
        .await
        .expect("sembrar");
    let mut harness = crate::construir_harness_con(
        &OpcionesRun::default(),
        sqlite.clone(),
        Arc::new(crate::ProgramadorMemoria::nuevo()),
        user,
    );
    harness.sqlite = Some(sqlite.clone());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::comandos::compactar_en_tui(&harness, conv, None, &tx).await;
    assert!(sqlite
        .conversacion_compactacion(user, conv)
        .expect("leer punto")
        .is_none());
    assert!(
        matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("no se compactó")),
        "debe avisar del no-op"
    );
    let historial = crate::tui::comandos::historial_turno_tui(
        &harness.persistencia,
        harness.sqlite.as_deref(),
        user,
        conv,
    )
    .await
    .expect("historial");
    assert_eq!(historial.len(), 1);
    assert_eq!(historial[0].role, "user");
}

#[tokio::test]
async fn compactar_en_tui_sin_bd_durable_avisa() {
    let sqlite = Arc::new(crate::PersistenciaSqlite::en_memoria().expect("BD en memoria"));
    let harness = crate::construir_harness_con(
        &OpcionesRun::default(),
        sqlite,
        Arc::new(crate::ProgramadorMemoria::nuevo()),
        Uuid::new_v4(),
    );
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    crate::tui::comandos::compactar_en_tui(&harness, Uuid::new_v4(), None, &tx).await;
    assert!(matches!(rx.try_recv(), Ok(EventoTui::Aviso(t)) if t.contains("BD durable")));
}

#[test]
fn paleta_y_ayuda_incluyen_compactar() {
    assert!(crate::tui::paleta::AYUDA_TUI.contains("/compactar"));
    assert!(crate::tui::paleta::comando_lleva_args("/compactar"));
    let nombres: Vec<&str> = crate::tui::paleta::COMANDOS_PALETA
        .iter()
        .map(|c| c.comando)
        .collect();
    assert!(nombres.contains(&"/compactar"), "paleta: {nombres:?}");
}
