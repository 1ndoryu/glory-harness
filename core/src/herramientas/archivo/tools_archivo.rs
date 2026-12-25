/* [29-08-2026] Tools de archivo del agente (plan-agente-ia-plugin, Fase 2).
 * SOLO se registran en AGENTE_MODO=local (dev). En producción no existen,
 * ni siquiera para admin (nunca editar el filesystem del contenedor).
 * file_write/file_patch son `efecto: true` → requieren aprobación en modo
 * predeterminado (política de modos, sección 9.2).
 *
 * Portado a Glory Harness (plan 318A-13, Fase 1c): solo depende de
 * `SandboxArchivos`, `diff` y el trait `AgentTool` del núcleo (agnóstica). */

use crate::diff::diff_lineas;
use crate::error::{Error, Result};
use crate::sandbox::{FileSystemPolicy, SandboxArchivos};
use crate::tool::{AgentTool, AgentToolContext, AgentToolResult};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::sync::Arc;

const MAX_LECTURA_LINEAS: u64 = 400;

/// Límite de búsqueda de archivos: resultados, profundidad y tamaño agregado.
const FILE_SEARCH_MAX_RESULTADOS: usize = 50;
const FILE_SEARCH_MAX_PROFUNDIDAD: usize = 6;
const FILE_SEARCH_MAX_TAMANO_AGREGADO: u64 = 2 * 1024 * 1024; // 2MB

/// Numera las líneas como `cat -n` (`   1| texto`) desde `inicio`: el modelo
/// cuenta líneas mal de memoria y citaba `archivo:línea` equivocada (bench t05).
fn numerar_lineas(texto: &str, inicio: u64) -> String {
    let mut salida = String::with_capacity(texto.len() + texto.lines().count() * 6);
    for (i, linea) in texto.lines().enumerate() {
        salida.push_str(&format!("{:>4}| {}\n", inicio as usize + i, linea));
    }
    salida
}

/// Archivo completo (truncado a 1 MB) y aviso si se truncó.
fn leer_completo(sandbox: &SandboxArchivos, ruta: &str) -> Result<(String, String)> {
    let (contenido, truncado) = sandbox.leer(ruta, FileSystemPolicy::MAX_LECTURA_BYTES)?;
    let aviso = if truncado {
        "\n[AVISO: archivo truncado a 1MB]".to_string()
    } else {
        String::new()
    };
    Ok((contenido, aviso))
}

/// Ventana `offset_linea`/`limite_lineas` y su resumen para la cabecera.
fn leer_ventana(
    sandbox: &SandboxArchivos,
    ruta: &str,
    off: u64,
    lim: u64,
) -> Result<(String, String)> {
    let (texto, total, hay_mas) = sandbox.leer_rango_lineas(ruta, off as usize, lim as usize)?;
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

pub struct ToolFileRead;

#[async_trait]
impl AgentTool for ToolFileRead {
    fn id(&self) -> &'static str {
        "file_read"
    }
    fn descripcion(&self) -> &'static str {
        "Lee un archivo del workspace local y devuelve su contenido.\nFORMATO DE SALIDA: el contenido numerado por líneas (`1| ...`, como `cat -n`; con rango empieza en `offset_linea`) dentro de un bloque ``` (con aviso si se truncó); usa el número de la izquierda para citar `archivo:línea` sin contarlas a mano; con rango, el encabezado declara el rango leído (p. ej. líneas 1-40 de 200).\nLÍMITES: máx 1 MB por lectura (se trunca con aviso); con `offset_linea`/`limite_lineas` (1-based, obligatorios juntos) solo se lee esa ventana, de máximo 400 líneas, y se indica si hay más; solo rutas dentro del workspace; archivos de secretos bloqueados.\nCUÁNDO USARLA: antes de editar un archivo (file_patch/file_write) o para responder sobre código existente; para archivos grandes lee por rangos de ~40-400 líneas encadenando `offset_linea`. Para localizar archivos usa file_search.\nERRORES: ruta inexistente, fuera del workspace, bloqueada por secreto o rango fuera de límites."
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "ruta": {"type": "string", "description": "Ruta relativa al workspace (ej. src/main.rs)"},
                "offset_linea": {"type": "integer", "minimum": 1, "description": "Primera línea a leer (1-based). Opcional: sin él se lee desde el inicio."},
                "limite_lineas": {"type": "integer", "minimum": 1, "maximum": 400, "description": "Máximo de líneas de la ventana (hasta 400). Opcional: sin él se lee el archivo completo hasta 1 MB."}
            },
            "required": ["ruta"]
        })
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let sandbox = obtener_sandbox(ctx)?;
        let ruta = argumentos
            .get("ruta")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("ruta requerida".into()))?;
        let offset = argumentos.get("offset_linea").and_then(Value::as_u64);
        let limite = argumentos.get("limite_lineas").and_then(Value::as_u64);
        if limite.is_some_and(|valor| valor > MAX_LECTURA_LINEAS) {
            return Err(Error::Argumentos(format!(
                "limite_lineas no puede superar {MAX_LECTURA_LINEAS}"
            )));
        }
        // Sin rango: archivo completo (truncado a 1 MB); con rango, la ventana.
        let (contenido, aviso, resumen_rango) = match (offset, limite) {
            (None, None) => {
                let (contenido, aviso) = leer_completo(sandbox, ruta)?;
                (contenido, aviso, None)
            }
            (Some(off), Some(lim)) => {
                let (texto, resumen) = leer_ventana(sandbox, ruta, off, lim)?;
                (texto, String::new(), Some(resumen))
            }
            // Solo uno de los dos: sin ventana completa, no tiene sentido.
            _ => {
                return Err(Error::Argumentos(
                    "offset_linea y limite_lineas deben ir juntos".into(),
                ));
            }
        };
        let cabecera = match &resumen_rango {
            Some(rango) => format!("[lectura de {rango}]\n"),
            None => String::new(),
        };
        let cuerpo = numerar_lineas(&contenido, offset.unwrap_or(1));
        let resumen = match &resumen_rango {
            Some(rango) => format!("lectura {} · {rango}", sandbox.ruta_presentable(ruta)),
            None => format!(
                "lectura {} ({} bytes)",
                sandbox.ruta_presentable(ruta),
                contenido.len()
            ),
        };
        Ok(AgentToolResult::ok(
            format!("{cabecera}```\n{cuerpo}```{aviso}"),
            resumen,
        ))
    }
}

use super::mostrar_archivo::ToolMostrarArchivo;

pub struct ToolFileWrite;

#[async_trait]
impl AgentTool for ToolFileWrite {
    fn id(&self) -> &'static str {
        "file_write"
    }
    fn descripcion(&self) -> &'static str {
        "Escribe un archivo COMPLETO en el workspace (crea o sobrescribe). Requiere aprobación en modo predeterminado.\nREGLAS DE USO: archivo nuevo o reescritura de casi todo (~>= 80%) → file_write. Cambio puntual de < ~20% del archivo → file_patch (más seguro).\nFORMATO DE SALIDA: confirmación con ruta y bytes escritos.\nLÍMITES: contenido no vacío, máx 1 MB; solo rutas dentro del workspace.\nERRORES: ruta fuera del workspace o bloqueada por el sandbox."
    }
    fn efecto(&self) -> bool {
        true
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "ruta": {"type": "string", "description": "Ruta relativa al workspace"},
                "contenido": {"type": "string", "description": "Contenido COMPLETO del archivo (reescribe todo; para cambios puntuales usa file_patch)"}
            },
            "required": ["ruta", "contenido"]
        })
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let sandbox = obtener_sandbox(ctx)?;
        let ruta = argumentos
            .get("ruta")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("ruta requerida".into()))?;
        let contenido = argumentos
            .get("contenido")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("contenido requerido".into()))?;
        /* Diff contra el contenido previo (archivo nuevo → vacío) para
         * mostrarlo en el front (Fase 4). */
        let previo = sandbox
            .leer(ruta, FileSystemPolicy::MAX_LECTURA_BYTES)
            .map(|(contenido_previo, _)| contenido_previo)
            .unwrap_or_default();
        /* [318A-16 F5] Modo plan: la escritura NO se aplica; se registra la
         * propuesta (diff contra el contenido actual) en la store del plan.
         * El humano aprueba el diff acumulado y `aplicar_plan` escribe. */
        if let Some(plan) = &ctx.plan {
            let diff = crate::plan::registrar_cambio(plan, ruta, &previo, contenido);
            return Ok(AgentToolResult::ok_con_diff(
                format!(
                    "PROPUESTA (modo plan) para '{}': registrada, NO aplicada. Espera la aprobación del plan para escribir.",
                    sandbox.ruta_presentable(ruta)
                ),
                format!("propuesta {}", sandbox.ruta_presentable(ruta)),
                diff,
            ));
        }
        sandbox.escribir(ruta, contenido)?;
        Ok(AgentToolResult::ok_con_diff(
            format!(
                "Archivo '{}' escrito ({} bytes).",
                sandbox.ruta_presentable(ruta),
                contenido.len()
            ),
            format!("escritura {}", sandbox.ruta_presentable(ruta)),
            diff_lineas(&previo, contenido),
        ))
    }
}

pub struct ToolFilePatch;

#[async_trait]
impl AgentTool for ToolFilePatch {
    fn id(&self) -> &'static str {
        "file_patch"
    }
    fn descripcion(&self) -> &'static str {
        "Aplica un reemplazo puntual (buscar → reemplazar) dentro de un archivo. Requiere aprobación en modo predeterminado.\nREGLAS DE USO: cambio puntual de < ~20% del archivo → file_patch; crear o reescribir casi todo → file_write.\nREQUISITOS: 'buscar' debe ser texto EXACTO y ÚNICO en el archivo (respeta indentación). Si aparece N veces la tool falla con error claro: amplía el fragmento hasta que sea único o usa file_write.\nFORMATO DE SALIDA: confirmación con la ruta parcheada.\nERRORES: buscar vacío, no encontrado, o ambiguo (N ocurrencias)."
    }
    fn efecto(&self) -> bool {
        true
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "ruta": {"type": "string", "description": "Ruta relativa al workspace"},
                "buscar": {"type": "string", "description": "Texto EXACTO y ÚNICO a reemplazar (incluye indentación; si aparece varias veces, amplía el fragmento)"},
                "reemplazar": {"type": "string", "description": "Texto nuevo que sustituye a 'buscar'"}
            },
            "required": ["ruta", "buscar", "reemplazar"]
        })
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let sandbox = obtener_sandbox(ctx)?;
        let ruta = argumentos
            .get("ruta")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("ruta requerida".into()))?;
        let buscar = argumentos
            .get("buscar")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("buscar requerido".into()))?;
        let reemplazar = argumentos
            .get("reemplazar")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if buscar.is_empty() {
            return Err(Error::Argumentos("buscar no puede estar vacío".into()));
        }
        let (original, _) = sandbox.leer(ruta, FileSystemPolicy::MAX_LECTURA_BYTES)?;
        let ocurrencias = original.matches(buscar).count();
        if ocurrencias == 0 {
            return Err(Error::NoEncontrado(format!(
                "No se encontró '{buscar}' en '{ruta}'"
            )));
        }
        if ocurrencias > 1 {
            return Err(Error::Argumentos(format!(
                "'{buscar}' aparece {ocurrencias} veces; usa file_write o un patrón más específico"
            )));
        }
        let nuevo = original.replacen(buscar, &reemplazar, 1);
        /* [318A-16 F5] Modo plan: mismo desvío que file_write — se registra
         * la propuesta y NO se escribe hasta la aprobación del plan. */
        if let Some(plan) = &ctx.plan {
            let diff = crate::plan::registrar_cambio(plan, ruta, &original, &nuevo);
            return Ok(AgentToolResult::ok_con_diff(
                format!(
                    "PROPUESTA (modo plan) para '{}': registrada, NO aplicada. Espera la aprobación del plan para aplicar el parche.",
                    sandbox.ruta_presentable(ruta)
                ),
                format!("propuesta {}", sandbox.ruta_presentable(ruta)),
                diff,
            ));
        }
        sandbox.escribir(ruta, &nuevo)?;
        Ok(AgentToolResult::ok_con_diff(
            format!("Parche aplicado en '{}'.", sandbox.ruta_presentable(ruta)),
            format!("parche {}", sandbox.ruta_presentable(ruta)),
            diff_lineas(&original, &nuevo),
        ))
    }
}

/// Búsqueda de archivos dentro del workspace con límites (profundidad,
/// resultados y tamaño agregado — un glob recursivo sobre OneDrive puede
/// bloquear el proceso si no se acota).
pub struct ToolFileSearch;

#[async_trait]
impl AgentTool for ToolFileSearch {
    fn id(&self) -> &'static str {
        "file_search"
    }
    fn descripcion(&self) -> &'static str {
        "Busca archivos por nombre o patrón dentro del workspace y devuelve rutas relativas.\nFORMATO DE SALIDA: una ruta relativa por línea (máx 50).\nLÍMITES: profundidad 6, 2 MB agregados; ignora node_modules, target, .git, .next y dist. Patrones: subcadena ('main'), '*.rs' (termina en) o 'main*' (empieza por).\nCUÁNDO USARLA: localizar archivos antes de leer/editarlos; NO devuelve contenido.\nERRORES: sin resultados → 'Sin resultados.'"
    }
    fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "patron": {"type": "string", "description": "Subcadena o patrón del nombre (ej. 'main', '*.rs')"}
            },
            "required": ["patron"]
        })
    }
    async fn ejecutar(
        &self,
        ctx: &AgentToolContext<'_>,
        argumentos: Value,
    ) -> Result<AgentToolResult> {
        let sandbox = obtener_sandbox(ctx)?;
        let patron = argumentos
            .get("patron")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Argumentos("patron requerido".into()))?
            .to_ascii_lowercase();
        let raiz = sandbox
            .resolver(".")
            .unwrap_or_else(|_| sandbox.raiz().to_path_buf());
        let mut resultados: Vec<String> = Vec::new();
        let mut tamano_agregado = 0u64;
        buscar_recursivo(
            &raiz,
            &raiz,
            &patron,
            0,
            &mut resultados,
            &mut tamano_agregado,
        );
        let contenido = if resultados.is_empty() {
            "Sin resultados.".to_string()
        } else {
            resultados.join("\n")
        };
        Ok(AgentToolResult::ok(
            contenido,
            format!("{} archivos para '{patron}'", resultados.len()),
        ))
    }
}

fn buscar_recursivo(
    raiz: &std::path::Path,
    dir: &std::path::Path,
    patron: &str,
    profundidad: usize,
    resultados: &mut Vec<String>,
    tamano_agregado: &mut u64,
) {
    if profundidad > FILE_SEARCH_MAX_PROFUNDIDAD
        || resultados.len() >= FILE_SEARCH_MAX_RESULTADOS
        || *tamano_agregado >= FILE_SEARCH_MAX_TAMANO_AGREGADO
    {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let ruta = entry.path();
        let nombre = entry.file_name().to_string_lossy().to_lowercase();
        if ruta.is_dir() {
            /* Saltar carpetas que son claramente no-código y enormes. */
            if matches!(
                nombre.as_str(),
                "node_modules" | "target" | ".git" | ".next" | "dist"
            ) {
                continue;
            }
            buscar_recursivo(
                raiz,
                &ruta,
                patron,
                profundidad + 1,
                resultados,
                tamano_agregado,
            );
        } else if nombre.contains(patron) || glob_simple(patron, &nombre) {
            if let Ok(metadata) = entry.metadata() {
                *tamano_agregado += metadata.len();
            }
            let rel = ruta
                .strip_prefix(raiz)
                .unwrap_or(&ruta)
                .to_string_lossy()
                .replace('\\', "/");
            resultados.push(rel);
        }
    }
}

/// Soporte mínimo de glob: `*.rs` → termina en .rs; `main*` → empieza por main.
pub(crate) fn glob_simple(patron: &str, nombre: &str) -> bool {
    if let Some(resto) = patron.strip_prefix("*.") {
        return nombre.ends_with(&format!(".{resto}"));
    }
    if patron.starts_with('*') {
        return nombre.ends_with(patron.trim_start_matches('*'));
    }
    if patron.ends_with('*') {
        return nombre.starts_with(patron.trim_end_matches('*'));
    }
    false
}

/// Obtiene el sandbox del contexto. El runtime lo inyecta en el contexto de
/// las tools cuando AGENTE_MODO=local; si no hay sandbox (prod), error claro.
pub(crate) fn obtener_sandbox<'a>(ctx: &'a AgentToolContext<'a>) -> Result<&'a SandboxArchivos> {
    ctx.sandbox_archivos
        .as_ref()
        .map(|s| s.as_ref())
        .ok_or_else(|| {
            Error::Validacion(
                "Las tools de archivo solo están disponibles en modo local (AGENTE_MODO=local)"
                    .into(),
            )
        })
}

/// Registra las tools de archivo SOLO si hay sandbox (local). Devuelve false
/// en producción (fail-closed: no se registran, ni siquiera admin).
pub fn registrar_tools_archivo(
    registry: &mut crate::tool::AgentToolRegistry,
    sandbox: Option<Arc<SandboxArchivos>>,
) -> bool {
    let Some(sandbox) = sandbox else {
        return false;
    };
    /* El sandbox viaja en el contexto vía registro adjunto al runtime. Las
     * tools lo leen del contexto. */
    registry.registrar_sandbox(sandbox);
    registry.registrar(Box::new(ToolFileRead));
    /* [129A-10 F2] Vista de archivos en el panel Files (lectura libre). */
    registry.registrar(Box::new(ToolMostrarArchivo));
    registry.registrar(Box::new(ToolFileWrite));
    registry.registrar(Box::new(ToolFilePatch));
    registry.registrar(Box::new(ToolFileSearch));
    /* [089A-6] Búsqueda por contenido (índice tgrep integrado + fallback
     * local; vive en `content_search.rs`). */
    registry.registrar(Box::new(super::content_search::ToolContentSearch));
    /* [Bloque 3, F7] El mapa necesita la raíz del workspace: mismo
     * fail-closed (solo con sandbox local). */
    crate::repo_map::registrar_tool_repo_map(registry);
    true
}

#[cfg(test)]
#[path = "tools_archivo_pruebas.rs"]
mod pruebas;
