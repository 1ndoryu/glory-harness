//! [V63] Métodos de `UiEstado` (estado visible de la TUI): extraídos de
//! `mod.rs` para devolverlo bajo el tope de líneas efectivas. La struct y
//! `CacheFilas` viven en `mod.rs`; aquí solo su comportamiento.

use super::*;

impl UiEstado {
    pub(super) fn nuevo() -> Self {
        Self {
            mensajes: Vec::new(),
            entrada: String::new(),
            cursor: 0,
            estado: String::new(),
            uso: UsoTurno::default(),
            ocupado: false,
            salir: false,
            siguiendo_final: true,
            scroll_manual: 0,
            max_scroll: 0,
            alto_visible: 0,
            ancho_entrada: 80,
            paleta_abierta: false,
            paleta_idx: 0,
            sugerencia_idx: 0,
            sugerencias_ocultas: false,
            modo: "predeterminado".into(),
            git: None,
            contexto_pct: None,
            selector: None,
            aprobacion: None,
            modelo: None,
            razonamiento: None,
            razonamiento_visible: false,
            diffs_visibles: false,
            detalle: DetalleNivel::Compacto,
            panel_lateral: true,
            panel_tab: 0,
            workspace: None,
            archivos: Vec::new(),
            cache_filas: CacheFilas {
                ancho: 0,
                incluidos: 0,
                filas: Vec::new(),
                razonamiento_visible: false,
                diffs_visibles: false,
                detalle: DetalleNivel::Compacto,
            },
        }
    }

    /// Inserta un carácter en la posición del cursor (índice de chars).
    pub(super) fn insertar(&mut self, c: char) {
        self.reiniciar_sugerencias();
        let idx = byte_index(&self.entrada, self.cursor);
        self.entrada.insert(idx, c);
        self.cursor += 1;
    }

    /// Borra el carácter anterior al cursor (índice de chars).
    pub(super) fn retroceder(&mut self) {
        self.reiniciar_sugerencias();
        if self.cursor > 0 {
            self.cursor -= 1;
            let idx = byte_index(&self.entrada, self.cursor);
            self.entrada.remove(idx);
        }
    }

    /// Borra el carácter en la posición del cursor (tecla Delete).
    pub(super) fn borrar_adelante(&mut self) {
        self.reiniciar_sugerencias();
        if self.cursor < self.entrada.chars().count() {
            let idx = byte_index(&self.entrada, self.cursor);
            self.entrada.remove(idx);
        }
    }

    /// Pega texto en la entrada (bracketed paste): normaliza los saltos a
    /// `\n`, cambia tabuladores por espacio y conserva los saltos (la entrada
    /// es multilínea) insertando en la posición del cursor.
    pub(super) fn pegar(&mut self, texto: &str) {
        let normalizado = texto.replace("\r\n", "\n").replace('\r', "\n");
        let limpio: String = normalizado
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        if limpio.is_empty() {
            return;
        }
        self.reiniciar_sugerencias();
        let idx = byte_index(&self.entrada, self.cursor);
        self.entrada.insert_str(idx, &limpio);
        self.cursor += limpio.chars().count();
    }

    /// Empieza el bloque del usuario con el texto enviado.
    pub(super) fn push_usuario(&mut self, texto: String) {
        self.mensajes.push(Bloque {
            rol: Rol::Usuario,
            cuerpo: texto,
            tools: Vec::new(),
            razonamiento: String::new(),
        });
    }

    /// `/nuevo`: vacía la conversación visible (mensajes y caché de filas) y
    /// vuelve a seguir el final; el historial de entrada (↑↓) se conserva.
    pub(super) fn reiniciar_conversacion(&mut self) {
        self.mensajes.clear();
        self.invalidar_cache();
        self.siguiendo_final = true;
        self.scroll_manual = 0;
        self.max_scroll = 0;
    }

    /// [V68] `/sesiones <id>`: sustituye la conversación visible por la
    /// cargada de SQLite y vuelve a seguir el final (la caché de filas se
    /// invalida porque los bloques son otros).
    pub(super) fn reemplazar_conversacion(&mut self, bloques: Vec<Bloque>) {
        self.mensajes = bloques;
        self.invalidar_cache();
        self.siguiendo_final = true;
        self.scroll_manual = 0;
        self.max_scroll = 0;
    }

    /// [V68] Cierra el selector emergente sin ejecutar nada.
    pub(super) fn cerrar_selector(&mut self) {
        self.selector = None;
    }

    /// [V68] Mueve la selección del selector una posición hacia arriba.
    pub(super) fn selector_arriba(&mut self) {
        if let Some(s) = self.selector.as_mut() {
            s.idx = s.idx.saturating_sub(1);
        }
    }

    /// [V68] Mueve la selección del selector una posición hacia abajo.
    pub(super) fn selector_abajo(&mut self) {
        if let Some(s) = self.selector.as_mut() {
            let ultimo = s.opciones.len().saturating_sub(1);
            s.idx = (s.idx + 1).min(ultimo);
        }
    }

    /// [V68] Comando de la opción activa del selector (lo reenvía la UI).
    pub(super) fn comando_selector_actual(&self) -> Option<String> {
        let s = self.selector.as_ref()?;
        s.opciones.get(s.idx).map(|o| o.comando.clone())
    }

    /// Añade un aviso del sistema (p. ej. `/ayuda`) como bloque del historial.
    pub(super) fn push_aviso(&mut self, texto: String) {
        self.mensajes.push(Bloque {
            rol: Rol::Aviso,
            cuerpo: texto,
            tools: Vec::new(),
            razonamiento: String::new(),
        });
    }

    /// Añade un error como bloque de la conversación. Si el último bloque es
    /// un asistente vacío (el turno falló antes de responder), lo quita para
    /// no dejar una cabecera `asistente ·` huérfana.
    pub(super) fn push_error(&mut self, texto: String) {
        if let Some(ultimo) = self.mensajes.last() {
            if ultimo.rol == Rol::Asistente
                && ultimo.cuerpo.is_empty()
                && ultimo.tools.is_empty()
                && ultimo.razonamiento.is_empty()
            {
                self.mensajes.pop();
            }
        }
        self.mensajes.push(Bloque {
            rol: Rol::Error,
            cuerpo: texto,
            tools: Vec::new(),
            razonamiento: String::new(),
        });
        self.estado.clear();
    }

    /// Empieza el bloque del asistente (vacío hasta que llegan tokens/tools).
    pub(super) fn push_asistente(&mut self) {
        self.mensajes.push(Bloque {
            rol: Rol::Asistente,
            cuerpo: String::new(),
            tools: Vec::new(),
            razonamiento: String::new(),
        });
    }

    /// Añade un fragmento de texto al cuerpo del bloque del asistente en curso.
    pub(super) fn push_token(&mut self, token: &str) {
        if let Some(ultimo) = self.mensajes.last_mut() {
            if ultimo.rol == Rol::Asistente {
                ultimo.cuerpo.push_str(token);
                return;
            }
        }
        // Sin bloque de asistente (caso raro): crea uno.
        self.mensajes.push(Bloque {
            rol: Rol::Asistente,
            cuerpo: token.to_string(),
            tools: Vec::new(),
            razonamiento: String::new(),
        });
    }

    /// Marca la tool como en curso (la añade al bloque del asistente actual).
    pub(super) fn tool_inicio(&mut self, tool: String, argumentos: Option<serde_json::Value>) {
        // Garantiza un bloque de asistente en curso y toma su referencia sin
        // `.unwrap()` (si acabamos de crearlo, `last_mut` siempre es `Some`).
        if !matches!(self.mensajes.last(), Some(b) if b.rol == Rol::Asistente) {
            self.mensajes.push(Bloque {
                rol: Rol::Asistente,
                cuerpo: String::new(),
                tools: Vec::new(),
                razonamiento: String::new(),
            });
        }
        let bloque = match self.mensajes.last_mut() {
            Some(b) if b.rol == Rol::Asistente => b,
            // Caso imposible tras el push anterior; si llegara, no añade tool.
            _ => return,
        };
        let ya_activa = bloque
            .tools
            .iter()
            .any(|t| t.tool == tool && t.estado == ToolEstado::EnCurso);
        if !ya_activa {
            bloque.tools.push(ToolLinea {
                tool,
                estado: ToolEstado::EnCurso,
                resumen: None,
                diff: None,
                argumentos,
                salida: None,
            });
        }
    }

    /// Cierra la última tool en curso con el mismo nombre (ok/error) y su
    /// resumen/diff si los trajo el evento.
    pub(super) fn tool_fin(
        &mut self,
        tool: &str,
        ok: bool,
        resumen: Option<String>,
        diff: Option<String>,
        salida: Option<String>,
    ) {
        let bloque = match self.mensajes.last_mut() {
            Some(b) if b.rol == Rol::Asistente => b,
            _ => return,
        };
        if let Some(t) = bloque
            .tools
            .iter_mut()
            .rev()
            .find(|t| t.tool == tool && t.estado == ToolEstado::EnCurso)
        {
            t.estado = if ok {
                ToolEstado::Ok
            } else {
                ToolEstado::Error
            };
            t.resumen = resumen;
            t.diff = diff;
            t.salida = salida;
        } else if !ok {
            // Error sin ToolStart previo: se muestra igualmente.
            bloque.tools.push(ToolLinea {
                tool: tool.to_string(),
                estado: ToolEstado::Error,
                resumen,
                diff,
                argumentos: None,
                salida,
            });
        }
    }

    /// Sube `paso` filas el historial (hacia el inicio). Si veníamos siguiendo
    /// el final, parte de `max_scroll` para no saltar al principio.
    pub(super) fn scroll_arriba(&mut self, paso: u16) {
        let base = if self.siguiendo_final {
            self.max_scroll
        } else {
            self.scroll_manual
        };
        self.scroll_manual = base.saturating_sub(paso);
        self.siguiendo_final = false;
    }

    /// Baja `paso` filas el historial (hacia el final). Al alcanzar
    /// `max_scroll` vuelve a seguir el final automáticamente.
    pub(super) fn scroll_abajo(&mut self, paso: u16) {
        if self.siguiendo_final {
            return;
        }
        let nuevo = self.scroll_manual.saturating_add(paso);
        if nuevo >= self.max_scroll {
            self.scroll_manual = self.max_scroll;
            self.siguiendo_final = true;
        } else {
            self.scroll_manual = nuevo;
        }
    }

    /// `Ctrl+G`: ir al inicio del historial.
    pub(super) fn scroll_inicio(&mut self) {
        self.scroll_manual = 0;
        self.siguiendo_final = false;
    }

    /// `Ctrl+Alt+G`: volver al final y seguir el streaming.
    pub(super) fn scroll_final(&mut self) {
        self.scroll_manual = self.max_scroll;
        self.siguiendo_final = true;
    }

    /// Abre la paleta de comandos con el primer elemento seleccionado.
    pub(super) fn abrir_paleta(&mut self) {
        self.paleta_abierta = true;
        self.paleta_idx = 0;
    }

    /// Cierra la paleta sin ejecutar nada.
    pub(super) fn cerrar_paleta(&mut self) {
        self.paleta_abierta = false;
    }

    /// Mueve la selección de la paleta una posición hacia arriba.
    pub(super) fn paleta_arriba(&mut self) {
        self.paleta_idx = self.paleta_idx.saturating_sub(1);
    }

    /// Mueve la selección de la paleta una posición hacia abajo.
    pub(super) fn paleta_abajo(&mut self) {
        let ultimo = paleta::COMANDOS_PALETA.len().saturating_sub(1);
        self.paleta_idx = (self.paleta_idx + 1).min(ultimo);
    }

    /// Comando slash seleccionado en la paleta.
    pub(super) fn comando_paleta_actual(&self) -> Option<&'static str> {
        paleta::COMANDOS_PALETA
            .get(self.paleta_idx)
            .map(|c| c.comando)
    }

    /// [V71] Guarda el pensamiento completo del modelo en el bloque del
    /// asistente en curso (se pinta plegado salvo `Ctrl+R`).
    pub(super) fn push_razonamiento(&mut self, texto: &str) {
        let texto = texto.trim();
        if texto.is_empty() {
            return;
        }
        if !matches!(self.mensajes.last(), Some(b) if b.rol == Rol::Asistente) {
            self.push_asistente();
        }
        let Some(b) = self.mensajes.last_mut() else {
            return;
        };
        if b.rol != Rol::Asistente {
            return;
        }
        if !b.razonamiento.is_empty() {
            b.razonamiento.push('\n');
        }
        b.razonamiento.push_str(texto);
    }

    /// [V71] Anota un archivo tocado por una tool (sin duplicados) para el
    /// panel lateral.
    pub(super) fn registrar_archivo(&mut self, ruta: String) {
        let ruta = ruta.trim();
        if ruta.is_empty() || self.archivos.iter().any(|a| a == ruta) {
            return;
        }
        self.archivos.push(ruta.to_string());
    }

    /// [V71] `Ctrl+R`: pliega o despliega el razonamiento de los bloques.
    pub(super) fn alternar_razonamiento(&mut self) {
        self.razonamiento_visible = !self.razonamiento_visible;
        self.invalidar_cache();
    }

    /// [V71] `Ctrl+D`: pliega o despliega los diffs de las tools.
    pub(super) fn alternar_diffs(&mut self) {
        self.diffs_visibles = !self.diffs_visibles;
        self.invalidar_cache();
    }

    /// [V109] `Ctrl+E`: cicla el nivel de detalle (`compacto → intermedio →
    /// completo → compacto`) e invalida la caché de filas.
    pub(super) fn alternar_detalle(&mut self) -> DetalleNivel {
        let nuevo = self.detalle.siguiente();
        self.fijar_detalle(nuevo);
        nuevo
    }

    /// [V109] Aplica un nivel de detalle ya validado e invalida la caché.
    pub(super) fn fijar_detalle(&mut self, nivel: DetalleNivel) {
        self.detalle = nivel;
        self.invalidar_cache();
    }

    /// [V109] `/detalle <nombre>`: valida y aplica el nivel; error con las
    /// opciones válidas si el nombre no existe.
    pub(super) fn aplicar_detalle(&mut self, nombre: &str) -> Result<DetalleNivel, String> {
        match DetalleNivel::desde_nombre(nombre) {
            Some(nivel) => {
                self.fijar_detalle(nivel);
                Ok(nivel)
            }
            None => Err(format!(
                "detalle desconocido `{nombre}`: usa {}",
                detalle::NIVELES_DETALLE.join(", ")
            )),
        }
    }

    /// [V71] `Ctrl+B`: muestra u oculta el panel lateral (>= 120 columnas).
    pub(super) fn alternar_panel(&mut self) {
        self.panel_lateral = !self.panel_lateral;
    }

    /// [V75] `Ctrl+T`: pasa a la siguiente pestaña del panel lateral
    /// (`Resumen` → `Archivos` → `Tools`) y lo muestra si estaba oculto.
    pub(super) fn siguiente_tab_panel(&mut self) {
        self.panel_tab = (self.panel_tab + 1) % paleta::TABS_PANEL.len();
        self.panel_lateral = true;
    }

    /// [V75] Índices de `COMANDOS_PALETA` que coinciden con la entrada `/`
    /// (vacío si no es un comando, ya tiene argumentos o se ocultaron).
    pub(super) fn sugerencias(&self) -> Vec<usize> {
        if self.sugerencias_ocultas {
            return Vec::new();
        }
        paleta::sugerencias_para(&self.entrada)
    }

    /// [V75] Reinicia la navegación de sugerencias al editar la entrada.
    pub(super) fn reiniciar_sugerencias(&mut self) {
        self.sugerencia_idx = 0;
        self.sugerencias_ocultas = false;
    }

    /// [V75] Mueve la selección de sugerencias una posición hacia arriba.
    pub(super) fn sugerencia_arriba(&mut self) {
        self.sugerencia_idx = self.sugerencia_idx.saturating_sub(1);
    }

    /// [V75] Mueve la selección de sugerencias hacia abajo (tope `total`).
    pub(super) fn sugerencia_abajo(&mut self, total: usize) {
        let ultimo = total.saturating_sub(1);
        self.sugerencia_idx = (self.sugerencia_idx + 1).min(ultimo);
    }

    /// [V75] Completa la entrada con el comando de la sugerencia `idx`
    /// (`Tab`); añade un espacio si el comando espera argumentos.
    pub(super) fn aplicar_sugerencia(&mut self, idx: usize) {
        let Some(cmd) = paleta::COMANDOS_PALETA.get(idx) else {
            return;
        };
        let mut texto = cmd.comando.to_string();
        if paleta::comando_lleva_args(cmd.comando) {
            texto.push(' ');
        }
        self.cursor = texto.chars().count();
        self.entrada = texto;
        self.reiniciar_sugerencias();
    }

    /// [V75] Oculta las sugerencias `/` sin cerrar la sesión (`Esc`).
    pub(super) fn ocultar_sugerencias(&mut self) {
        self.sugerencias_ocultas = true;
    }

    /// [V75] `/tema <nombre>`: cambia la paleta en caliente e invalida la
    /// caché de filas (las filas ya envueltas llevaban los colores viejos).
    pub(super) fn aplicar_tema(&mut self, nombre: &str) -> Result<&'static str, String> {
        match paleta::fijar_tema(nombre) {
            Some(canonico) => {
                self.invalidar_cache();
                Ok(canonico)
            }
            None => Err(format!(
                "tema desconocido `{nombre}`: usa {}",
                paleta::nombres_tema().join(", ")
            )),
        }
    }

    /// [V71] Invalida la caché de filas cerradas (cambia el plegado o el
    /// contenido de la conversación).
    fn invalidar_cache(&mut self) {
        self.cache_filas = CacheFilas {
            ancho: 0,
            incluidos: 0,
            filas: Vec::new(),
            razonamiento_visible: false,
            diffs_visibles: false,
            detalle: DetalleNivel::Compacto,
        };
    }
}
