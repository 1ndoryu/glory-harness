//! [V108] Lectura y edición multi-objetivo de las tools de archivo: `file_read`
//! con `rutas` (varios archivos en una llamada) y `file_patch` con `ediciones`
//! (varios reemplazos atómicos en el mismo archivo: si uno falla no se escribe
//! nada). Los helpers de lectura de un archivo viven aquí para que
//! `tools_archivo.rs` no crezca (`archivo-enorme`).

use serde_json::Value;

use crate::error::{Error, Result};
use crate::sandbox::{FileSystemPolicy, SandboxArchivos};
use crate::tool::AgentToolResult;

/// Tope de líneas de una ventana de lectura (`offset_linea` + `limite_lineas`).
pub(crate) const MAX_LECTURA_LINEAS: u64 = 400;
/// Rutas que admite una lectura múltiple (`file_read` con `rutas`).
const MAX_RUTAS: usize = 12;
/// Bytes agregados de una lectura múltiple antes de cortarla con aviso.
const TOPE_LECTURA_MULTI: usize = 1024 * 1024;
/// Pares `buscar` → `reemplazar` que admite un parche múltiple.
const MAX_EDICIONES: usize = 32;

/// Numera las líneas como `cat -n` (`   1| texto`) desde `inicio`: el modelo
/// cuenta líneas mal de memoria y citaba `archivo:línea` equivocada (bench t05).
pub(crate) fn numerar_lineas(texto: &str, inicio: u64) -> String {
    let mut salida = String::with_capacity(texto.len() + texto.lines().count() * 6);
    for (i, linea) in texto.lines().enumerate() {
        salida.push_str(&format!("{:>4}| {}\n", inicio as usize + i, linea));
    }
    salida
}

/// Archivo completo (truncado a 1 MB) y aviso si se truncó.
pub(crate) fn leer_completo(sandbox: &SandboxArchivos, ruta: &str) -> Result<(String, String)> {
    let (contenido, truncado) = sandbox
        .leer(ruta, FileSystemPolicy::MAX_LECTURA_BYTES)
        .map_err(|error| super::pistas::con_rutas(sandbox, ruta, error))?;
    let aviso = if truncado {
        "\n[AVISO: archivo truncado a 1MB]".to_string()
    } else {
        String::new()
    };
    Ok((contenido, aviso))
}

/// Ventana `offset_linea`/`limite_lineas` y su resumen para la cabecera.
pub(crate) fn leer_ventana(
    sandbox: &SandboxArchivos,
    ruta: &str,
    off: u64,
    lim: u64,
) -> Result<(String, String)> {
    let (texto, total, hay_mas) = sandbox
        .leer_rango_lineas(ruta, off as usize, lim as usize)
        .map_err(|error| super::pistas::con_rutas(sandbox, ruta, error))?;
    // Línea final real de la ventana: el archivo pudo acabar antes de `lim`,
    // así que se deriva del texto devuelto (unidas con `\n`: saltos + 1).
    let fin = if texto.is_empty() {
        off.saturating_sub(1)
    } else {
        off + texto.matches('\n').count() as u64
    };
    let ventana = if hay_mas {
        format!(" (hay más; usa offset_linea: {} para continuar)", fin + 1)
    } else {
        String::new()
    };
    Ok((texto, format!("líneas {off}-{fin} de {total}{ventana}")))
}

/// `file_read` con `rutas`: varios archivos completos en una sola llamada,
/// cada uno con su cabecera y líneas numeradas; tope de 12 rutas y 1 MB
/// agregado (al pasarlo se corta con aviso).
pub(crate) fn leer_varias(sandbox: &SandboxArchivos, argumentos: &Value) -> Result<AgentToolResult> {
    if argumentos.get("offset_linea").is_some() || argumentos.get("limite_lineas").is_some() {
        return Err(Error::Argumentos(
            "rutas no se combina con offset_linea/limite_lineas".into(),
        ));
    }
    let lista = argumentos
        .get("rutas")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Argumentos("rutas debe ser una lista de rutas".into()))?;
    if lista.is_empty() {
        return Err(Error::Argumentos("rutas no puede estar vacía".into()));
    }
    if lista.len() > MAX_RUTAS {
        return Err(Error::Argumentos(format!(
            "rutas admite como máximo {MAX_RUTAS} archivos"
        )));
    }
    let total_rutas = lista.len();
    let mut partes = Vec::with_capacity(total_rutas);
    let (mut bytes, mut leidos, mut cortada) = (0usize, 0usize, false);
    for (i, item) in lista.iter().enumerate() {
        let ruta = item
            .as_str()
            .ok_or_else(|| Error::Argumentos(format!("rutas[{i}] debe ser una cadena")))?;
        let (contenido, aviso) = leer_completo(sandbox, ruta)?;
        if leidos > 0 && bytes + contenido.len() > TOPE_LECTURA_MULTI {
            cortada = true;
            break;
        }
        bytes += contenido.len();
        leidos += 1;
        let cuerpo = numerar_lineas(&contenido, 1);
        partes.push(format!(
            "[archivo {}/{total_rutas}: {ruta}]\n```\n{cuerpo}```{aviso}",
            i + 1
        ));
    }
    let mut texto = partes.join("\n");
    if cortada {
        texto.push_str("\n[AVISO: lectura múltiple cortada en el límite de 1 MB; pide el resto aparte]");
    }
    Ok(AgentToolResult::ok(
        texto,
        format!("lectura de {leidos} archivos ({bytes} bytes)"),
    ))
}

/// Pares `buscar` → `reemplazar` de una llamada a `file_patch`: `ediciones`
/// (varias, atómicas) o el par suelto `buscar`/`reemplazar` (compatibilidad).
pub(crate) fn ediciones_de(argumentos: &Value) -> Result<Vec<(String, String)>> {
    let suelta = argumentos.get("buscar").is_some() || argumentos.get("reemplazar").is_some();
    if let Some(valor) = argumentos.get("ediciones") {
        if suelta {
            return Err(Error::Argumentos(
                "usa `buscar`/`reemplazar` o `ediciones`, no ambos".into(),
            ));
        }
        let lista = valor
            .as_array()
            .ok_or_else(|| Error::Argumentos("ediciones debe ser una lista".into()))?;
        if lista.is_empty() {
            return Err(Error::Argumentos("ediciones no puede estar vacía".into()));
        }
        if lista.len() > MAX_EDICIONES {
            return Err(Error::Argumentos(format!(
                "ediciones admite como máximo {MAX_EDICIONES} pares"
            )));
        }
        return lista
            .iter()
            .enumerate()
            .map(|(i, ed)| {
                let n = i + 1;
                let buscar = ed
                    .get("buscar")
                    .and_then(Value::as_str)
                    .ok_or_else(|| Error::Argumentos(format!("edición {n}: buscar requerido")))?;
                if buscar.is_empty() {
                    return Err(Error::Argumentos(format!(
                        "edición {n}: buscar no puede estar vacío"
                    )));
                }
                let reemplazar = ed.get("reemplazar").and_then(Value::as_str).unwrap_or("");
                Ok((buscar.to_string(), reemplazar.to_string()))
            })
            .collect();
    }
    let buscar = argumentos
        .get("buscar")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Argumentos("buscar o ediciones requeridos".into()))?;
    if buscar.is_empty() {
        return Err(Error::Argumentos("buscar no puede estar vacío".into()));
    }
    let reemplazar = argumentos.get("reemplazar").and_then(Value::as_str).unwrap_or("");
    Ok(vec![(buscar.to_string(), reemplazar.to_string())])
}

/// Aplica las ediciones en orden sobre una copia en memoria: cada `buscar`
/// debe aparecer EXACTAMENTE una vez en el texto vigente; si alguna falla se
/// devuelve el error con su índice y el archivo no se toca (atomicidad: la
/// escritura la hace el llamador solo con el resultado completo).
pub(crate) fn aplicar_ediciones(
    ruta: &str,
    original: &str,
    ediciones: &[(String, String)],
) -> Result<String> {
    let mut actual = original.to_string();
    let total = ediciones.len();
    for (i, (buscar, reemplazar)) in ediciones.iter().enumerate() {
        let prefijo = if total > 1 {
            format!("edición {}/{}: ", i + 1, total)
        } else {
            String::new()
        };
        let ocurrencias = actual.matches(buscar.as_str()).count();
        if ocurrencias == 0 {
            return Err(Error::NoEncontrado(format!(
                "{prefijo}{}",
                super::pistas::patch_sin_coincidencia(ruta, &actual, buscar)
            )));
        }
        if ocurrencias > 1 {
            return Err(Error::Argumentos(format!(
                "{prefijo}{}",
                super::pistas::patch_ambiguo(ruta, &actual, buscar, ocurrencias)
            )));
        }
        actual = actual.replacen(buscar.as_str(), reemplazar, 1);
    }
    Ok(actual)
}
