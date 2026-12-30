//! [V68] `/modelo` y `/sesiones` de la TUI: selectores emergentes dirigidos
//! por el worker (cada opción trae el comando que la UI reenvía al elegirla).
//! `/modelo` valida proveedor/modelo contra el catálogo de proveedores
//! directos y aplica razonamiento; `/sesiones` lista las conversaciones
//! guardadas en SQLite y `/sesiones <id>` las retoma (historial + transcripción
//! para `/export`). Vive aparte de `comandos.rs` y `worker.rs` para mantener
//! ambos bajo el tope de líneas efectivas.

use super::comandos::SesionTui;
use super::*;

use crate::InfoConversacion;
use glory_harness_core::llm::catalogo_proveedores;
use glory_harness_core::PersistenciaTurnos as _;

/// Niveles de razonamiento que ofrece `/modelo` (los mismos del CLI).
pub(crate) const RAZONAMIENTOS: &[&str] = &["none", "low", "medium", "high"];

/// Proveedor/modelo vigentes (mismos defaults que `tui()`).
pub(crate) fn modelo_actual(opciones: &OpcionesRun) -> (String, String) {
    let provider = opciones
        .provider
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .unwrap_or("opencode-go");
    let modelo = opciones
        .modelo
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or("hy4-flash");
    (provider.to_string(), modelo.to_string())
}

/// `true` si `(proveedor, modelo)` existe en el catálogo de proveedores
/// directos (fail-closed: lo que no está en el catálogo no se aplica).
pub(crate) fn modelo_valido(proveedor: &str, modelo: &str) -> bool {
    catalogo_proveedores()
        .iter()
        .any(|(p, modelos)| *p == proveedor && modelos.contains(&modelo))
}

/// `true` si `nivel` es un razonamiento aceptado (`default` se valida aparte).
pub(crate) fn razonamiento_valido(nivel: &str) -> bool {
    RAZONAMIENTOS.contains(&nivel)
}

/// Selector de modelos del catálogo; la opción activa es el modelo vigente.
pub(crate) fn selector_modelos(opciones: &OpcionesRun) -> SelectorTui {
    let (prov_act, mod_act) = modelo_actual(opciones);
    let mut opciones_sel = Vec::new();
    let mut idx = 0;
    for (prov, modelos) in catalogo_proveedores() {
        for modelo in modelos {
            let actual = prov == prov_act && modelo == mod_act;
            if actual {
                idx = opciones_sel.len();
            }
            opciones_sel.push(OpcionSelector {
                etiqueta: format!("{prov}/{modelo}"),
                detalle: if actual { "actual".into() } else { String::new() },
                comando: format!("/modelo {prov} {modelo}"),
            });
        }
    }
    SelectorTui {
        titulo: "modelo".into(),
        opciones: opciones_sel,
        idx,
    }
}

/// Selector de nivel de razonamiento (incluye «default del proveedor»).
pub(crate) fn selector_razonamiento(actual: Option<&str>) -> SelectorTui {
    let mut opciones_sel: Vec<OpcionSelector> = RAZONAMIENTOS
        .iter()
        .map(|nivel| OpcionSelector {
            etiqueta: (*nivel).to_string(),
            detalle: String::new(),
            comando: format!("/modelo razonamiento {nivel}"),
        })
        .collect();
    opciones_sel.push(OpcionSelector {
        etiqueta: "default".into(),
        detalle: "por defecto del proveedor".into(),
        comando: "/modelo razonamiento default".into(),
    });
    let idx = actual
        .and_then(|a| RAZONAMIENTOS.iter().position(|n| *n == a))
        .unwrap_or(RAZONAMIENTOS.len());
    SelectorTui {
        titulo: "razonamiento".into(),
        opciones: opciones_sel,
        idx,
    }
}

/// `/modelo`: sin argumento abre el selector de modelos; `proveedor modelo`
/// aplica el modelo y abre el de razonamiento; `proveedor modelo nivel` y
/// `razonamiento nivel` aplican ambos. Todo cambio marca
/// `reconstruir_harness` para que el worker reconstruya el harness perezoso
/// con las opciones nuevas (misma conversación).
pub(crate) fn comando_modelo(
    argumento: Option<&str>,
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &mut SesionTui,
    opciones: &mut OpcionesRun,
) {
    let tokens: Vec<&str> = argumento.unwrap_or("").split_whitespace().collect();
    match tokens.as_slice() {
        [] => {
            let _ = tx.send(EventoTui::Selector(selector_modelos(opciones)));
        }
        ["razonamiento", nivel] => aplicar_razonamiento(tx, sesion, opciones, nivel),
        [prov, modelo] => {
            if aplicar_modelo(tx, sesion, opciones, prov, modelo) {
                let _ = tx.send(EventoTui::Selector(selector_razonamiento(
                    opciones.razonamiento.as_deref(),
                )));
            }
        }
        [prov, modelo, nivel] => {
            if !razonamiento_valido(nivel) {
                aviso_razonamiento_invalido(tx, nivel);
                return;
            }
            if aplicar_modelo(tx, sesion, opciones, prov, modelo) {
                aplicar_razonamiento(tx, sesion, opciones, nivel);
            }
        }
        _ => {
            let _ = tx.send(EventoTui::Estado(
                "✗ uso: /modelo [proveedor modelo [razonamiento]] · /modelo razonamiento <nivel>"
                    .into(),
            ));
        }
    }
}

/// Valida y aplica proveedor/modelo; `false` si no está en el catálogo.
fn aplicar_modelo(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &mut SesionTui,
    opciones: &mut OpcionesRun,
    prov: &str,
    modelo: &str,
) -> bool {
    if !modelo_valido(prov, modelo) {
        let _ = tx.send(EventoTui::Estado(format!(
            "✗ modelo desconocido: {prov}/{modelo} (usa /modelo para ver el catálogo)"
        )));
        return false;
    }
    opciones.provider = Some(prov.to_string());
    opciones.modelo = Some(modelo.to_string());
    sesion.reconstruir_harness = true;
    let _ = tx.send(EventoTui::Modelo(prov.to_string(), modelo.to_string()));
    let _ = tx.send(EventoTui::Estado(format!("modelo: {prov}/{modelo}")));
    true
}

/// Valida y aplica el nivel de razonamiento (`default` = el del proveedor).
fn aplicar_razonamiento(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &mut SesionTui,
    opciones: &mut OpcionesRun,
    nivel: &str,
) {
    if nivel != "default" && !razonamiento_valido(nivel) {
        aviso_razonamiento_invalido(tx, nivel);
        return;
    }
    let nuevo = if nivel == "default" {
        None
    } else {
        Some(nivel.to_string())
    };
    opciones.razonamiento = nuevo.clone();
    sesion.reconstruir_harness = true;
    let _ = tx.send(EventoTui::Razonamiento(nuevo));
    let _ = tx.send(EventoTui::Estado(format!("razonamiento: {nivel}")));
}

fn aviso_razonamiento_invalido(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    nivel: &str,
) {
    let _ = tx.send(EventoTui::Estado(format!(
        "✗ razonamiento desconocido: {nivel} (usa {}|default)",
        RAZONAMIENTOS.join("|")
    )));
}

/// Título visible de una conversación guardada (las sin título llevan uno).
fn titulo_visible(titulo: &str) -> String {
    if titulo.trim().is_empty() {
        "(sin título)".to_string()
    } else {
        titulo.to_string()
    }
}

/// Opciones del selector de `/sesiones`: «nueva conversación» primero y luego
/// las conversaciones del usuario (la vigente marcada «actual»).
pub(crate) fn opciones_sesiones(lista: &[InfoConversacion], actual: Uuid) -> Vec<OpcionSelector> {
    let mut opciones_sel = vec![OpcionSelector {
        etiqueta: "＋ Nueva conversación".into(),
        detalle: "empieza limpia (/nuevo)".into(),
        comando: "/nuevo".into(),
    }];
    for c in lista {
        let mut detalle = c.actualizada_en.format("%Y-%m-%d %H:%M").to_string();
        if c.archivada {
            detalle.push_str(" · archivada");
        }
        if c.id == actual {
            detalle.push_str(" · actual");
        }
        opciones_sel.push(OpcionSelector {
            etiqueta: titulo_visible(&c.titulo),
            detalle,
            comando: format!("/sesiones {}", c.id),
        });
    }
    opciones_sel
}

/// Índice de la conversación vigente dentro de `opciones_sesiones` (0 = la
/// opción «nueva conversación» si la vigente no está guardada todavía).
fn indice_sesion(lista: &[InfoConversacion], actual: Uuid) -> usize {
    lista
        .iter()
        .position(|c| c.id == actual)
        .map(|i| i + 1)
        .unwrap_or(0)
}

/// `/sesiones`: abre el selector con las conversaciones del usuario en la BD
/// durable. La lista es síncrona (SQLite local); `/sesiones <id>` lo resuelve
/// el worker con `cambiar_sesion`.
pub(crate) fn comando_sesiones(
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
    sesion: &SesionTui,
) {
    let (tiendas, user_id) = match crate::run::abrir_tiendas_durables() {
        Ok(x) => x,
        Err(e) => {
            let _ = tx.send(EventoTui::Estado(format!("✗ no se pudo abrir la BD: {e}")));
            return;
        }
    };
    let lista = match tiendas.conversaciones_listar(user_id) {
        Ok(l) => l,
        Err(e) => {
            let _ = tx.send(EventoTui::Estado(format!(
                "✗ no se pudieron listar las sesiones: {e}"
            )));
            return;
        }
    };
    let idx = indice_sesion(&lista, sesion.conversacion_id);
    let _ = tx.send(EventoTui::Selector(SelectorTui {
        titulo: "sesiones".into(),
        opciones: opciones_sesiones(&lista, sesion.conversacion_id),
        idx,
    }));
}

/// Bloque visible y entrada de `/export` de un mensaje persistido; `None`
/// para roles distintos de `user`/`assistant` (p. ej. avisos de sistema).
fn bloque_de_mensaje(rol: &str, contenido: &str) -> Option<(Bloque, ItemExport)> {
    let bloque = match rol {
        "user" => Bloque {
            rol: Rol::Usuario,
            cuerpo: contenido.to_string(),
            razonamiento: String::new(),
            tools: Vec::new(),
        },
        "assistant" => Bloque {
            rol: Rol::Asistente,
            cuerpo: contenido.to_string(),
            razonamiento: String::new(),
            tools: Vec::new(),
        },
        _ => return None,
    };
    let item = if rol == "user" {
        ItemExport::usuario(contenido.to_string())
    } else {
        ItemExport::asistente(contenido.to_string(), Vec::new())
    };
    Some((bloque, item))
}

/// `/sesiones <id>`: valida que la conversación sea del usuario, carga sus
/// mensajes de SQLite y sustituye la conversación visible y la transcripción
/// (misma sesión de harness; `conversacion_id` pasa a la retomada).
pub(crate) async fn cambiar_sesion(
    sesion: &mut SesionTui,
    id_txt: &str,
    tx: &tokio::sync::mpsc::UnboundedSender<EventoTui>,
) {
    let Ok(id) = Uuid::parse_str(id_txt.trim()) else {
        let _ = tx.send(EventoTui::Estado("✗ id de sesión inválido".into()));
        return;
    };
    let (tiendas, user_id) = match crate::run::abrir_tiendas_durables() {
        Ok(x) => x,
        Err(e) => {
            let _ = tx.send(EventoTui::Estado(format!("✗ no se pudo abrir la BD: {e}")));
            return;
        }
    };
    let lista = match tiendas.conversaciones_listar(user_id) {
        Ok(l) => l,
        Err(e) => {
            let _ = tx.send(EventoTui::Estado(format!(
                "✗ no se pudieron listar las sesiones: {e}"
            )));
            return;
        }
    };
    let Some(conv) = lista.into_iter().find(|c| c.id == id) else {
        let _ = tx.send(EventoTui::Estado(format!(
            "✗ sesión no encontrada: {id}"
        )));
        return;
    };
    let mensajes = match tiendas.listar_mensajes(conv.id).await {
        Ok(m) => m,
        Err(e) => {
            let _ = tx.send(EventoTui::Estado(format!(
                "✗ no se pudo leer la sesión: {e}"
            )));
            return;
        }
    };
    let mut bloques = Vec::new();
    let mut transcripcion = Vec::new();
    for m in mensajes {
        if let Some((bloque, item)) = bloque_de_mensaje(&m.rol, &m.contenido) {
            bloques.push(bloque);
            transcripcion.push(item);
        }
    }
    sesion.conversacion_id = conv.id;
    sesion.transcripcion = transcripcion;
    let n = bloques.len();
    let _ = tx.send(EventoTui::CargarConversacion(bloques));
    let _ = tx.send(EventoTui::Aviso(format!(
        "sesión retomada: «{}» ({n} mensajes)",
        titulo_visible(&conv.titulo)
    )));
}
