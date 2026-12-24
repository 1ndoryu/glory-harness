/* [29-08-2026] Sandbox de archivos del agente (plan-agente-ia-plugin, Fase 2).
 * SOLO en AGENTE_MODO=local (dev): nunca en producción, ni siquiera admin.
 *
 * Validación de rutas para Windows/OneDrive:
 * - `canonicalize()` la ruta y verificar prefijo con separador + case-insensitive.
 * - Prohibido `..` y escapes fuera del workspace.
 * - Lista negra de secretos ANTES de leer (`.env`, `*.pem`, `.ssh`, `*_KEY`,
 *   `.git/config`) — la negación se aplica antes de mostrar contenido.
 * - Junctions/symlinks: canonicalize los resuelve; el check es sobre la ruta
 *   canónica (no escapa del workspace). */

use crate::error::Error;
use std::io::BufRead;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

/// [039A-3 P3] Puerto opcional de respaldo de archivos. `SandboxArchivos::`
/// `escribir` llama a este hook ANTES de cada escritura con la ruta relativa
/// **ya validada por el sandbox** y el contenido previo **completo en bytes**
/// (decisión §6.5: no truncado a 1 MB, o restaurar un archivo >1 MB quedaría
/// corrupto). La implementación por defecto (ausente) es no-op: CLI/task no
/// respaldan y el comportamiento de `escribir` no cambia.
///
/// El respaldo es observación, no contrato: si el hook falla, `escribir`
/// continúa (fail-open con log, §2.3) — un respaldo que falla no debe tumbar
/// el turno del agente.
pub trait RespaldoArchivos: Send + Sync {
    /// Guarda el respaldo del contenido previo. `relativa` está normalizada
    /// (ya resuelta por el sandbox, sin `..` ni escapes). `previo_bytes` es el
    /// contenido COMPLETO anterior (vacío si el archivo no existía) y
    /// `nuevo_contenido` es el texto que se va a escribir (para el hash
    /// posterior). El implementador decide la política (dedup, retención,
    /// índice por conversación).
    fn respaldar(
        &self,
        relativa: &str,
        previo_bytes: &[u8],
        nuevo_contenido: &str,
    ) -> Result<(), Error>;
}

/// Nombres de archivo/segmento que el agente NUNCA puede leer (secretos).
const SECRET_SEGMENTS: &[&str] = &[
    ".env",
    ".env.local",
    ".env.production",
    "id_rsa",
    "id_ed25519",
    "known_hosts",
    "config", // .git/config
    "credentials",
    "secrets",
];

const SECRET_EXTENSIONES: &[&str] = &["pem", "p12", "pfx", "key", "keystore", "jks"];

const SECRET_PREFIJOS: &[&str] = &["*_KEY", "*.key"];

/// [139A-8 F5n/S7] Política ÚNICA del filesystem. Los tres topes de lectura
/// (agent-tools 1 MB, panel Tauri 256 KB, panel web 256 KB) y los topes de
/// listado/búsqueda duplicados en `desktop/.../archivos/filesystem.rs` y
/// `cli/.../web_datos/files.rs` colapsan aquí: un bug de tope se arregla en
/// UN sitio. Tope unificado `MAX_LECTURA_BYTES = 1 MB`: el agente trunca con
/// aviso y los paneles devuelven `archivo_demasiado_grande` por encima del
/// tope. Se elige el valor MAYOR (1 MB, no 256 KB) para no romper lecturas
/// del agente que ya funcionan; el visor de los paneles sigue acotado (1 MB
/// cabe en el visor y en un mensaje del modelo). `MAX_LECTURA_LINEAS` (400
/// líneas) sigue local a `tools_archivo.rs`: es tope de VENTANA del agente,
/// no de bytes, y no colisiona con ningún tope de los paneles.
pub struct FileSystemPolicy;

impl FileSystemPolicy {
    /// Tope único de lectura en bytes (justificación en el struct).
    pub const MAX_LECTURA_BYTES: usize = 1_048_576;
    /// Tope de entradas por listado de directorio.
    pub const MAX_ENTRADAS: usize = 500;
    /// Tope de resultados de búsqueda.
    pub const MAX_RESULTADOS_BUSQUEDA: usize = 200;
    /// Profundidad máxima de la búsqueda recursiva.
    pub const MAX_PROFUNDIDAD_BUSQUEDA: usize = 24;
    /// Profundidad máxima del árbol en un listado.
    pub const MAX_PROFUNDIDAD_ARBOL: u8 = 3;
    /// Directorios que el explorador marca como ignorados (no se desciende).
    pub const EXCLUIDOS: [&'static str; 3] = [".git", "node_modules", "target"];

    /// ¿`nombre` (solo el nombre, sin ruta) está excluido del barrido?
    #[must_use]
    pub fn es_excluido(nombre: &str) -> bool {
        Self::EXCLUIDOS.contains(&nombre)
    }
}

/// [139A-8 F5n/S7] ÚNICA validación de contención del workspace.
/// `SandboxArchivos::resolver`/`resolver_para_escribir` delegan aquí, y los
/// adaptadores Tauri (`archivos/filesystem.rs`) y web (`web_datos/files.rs`)
/// también la usan: un fix de traversal se hace en UN sitio (K10: re-validar
/// toda ruta del backend con esta función). La lista negra de secretos
/// (`es_secreto`) NO se aplica aquí: es del AGENTE, no del explorador del
/// usuario (el usuario sí debe ver su propio `.env`).
///
/// [139A-8 F5n/K8] Endurecimiento: se deniega el componente final si es
/// symlink/junction (`rechazar_enlace`) y el llamador re-chequea tras la E/S
/// (`revalidar_contencion`). Ventana residual documentada: un rename
/// concurrente entre la validación y la E/S (requiere escritura en el propio
/// workspace, actor ya local); la revalidación lo convierte en error en vez
/// de E/S silenciosa fuera de sitio. Sin `OPENAT2` (Linux-only, no portable
/// a Windows): std estable + denegación de enlaces + revalidación.
pub fn contener_en_raiz(raiz_canonica: &Path, relativa: &str) -> Result<PathBuf, Error> {
    let ruta = Path::new(relativa.trim());
    if ruta.is_absolute() {
        return Err(Error::Sandbox("Solo rutas relativas al workspace".into()));
    }
    /* Prohibir `..` explícitamente (defensa en profundidad). */
    for componente in ruta.components() {
        if matches!(componente, Component::ParentDir) {
            return Err(Error::Sandbox("No se permiten rutas con '..'".into()));
        }
    }
    let raiz = if raiz_canonica.exists() {
        std::fs::canonicalize(raiz_canonica)
            .map_err(|error| Error::Validacion(format!("Workspace no accesible: {error}")))?
    } else {
        raiz_canonica.to_path_buf()
    };
    // Se empuja por componentes (path-join-sin-canonicalize) y se canonicaliza abajo.
    let mut candidata = raiz.clone();
    candidata.push(ruta);
    /* [K8] El componente final no puede ser un enlace: `canonicalize` lo
     * resolvería fuera y el check de prefijo llegaría tarde para quien ya
     * abrió el path sin resolver. La raíz se confía por construcción
     * (canonicalizada en `nuevo`/`raiz_activa`; un workspace montado en
     * junction —p. ej. OneDrive— no debe denegarse a sí mismo). */
    rechazar_enlace(&candidata, &raiz)?;
    let canonica = std::fs::canonicalize(&candidata)
        .map_err(|_| Error::NoEncontrado("La ruta no existe dentro del workspace".into()))?;
    if !contiene(&raiz, &canonica) {
        return Err(Error::Sandbox(
            "La ruta escapa del workspace (junctions/symlinks/..)".into(),
        ));
    }
    Ok(canonica)
}

/// [139A-8 F5n/K8] Deniega el componente final si es symlink/junction.
/// `Ok` si no existe aún (caso escritura nueva) o si es la propia raíz.
fn rechazar_enlace(candidata: &Path, raiz: &Path) -> Result<(), Error> {
    if candidata == raiz {
        return Ok(());
    }
    match std::fs::symlink_metadata(candidata) {
        Ok(meta) if meta.file_type().is_symlink() => Err(Error::Sandbox(
            "La ruta es un enlace simbólico/junction: acceso denegado".into(),
        )),
        _ => Ok(()),
    }
}

/// [139A-8 F5n/K8] Re-chequeo post-E/S contra TOCTOU por rename: la ruta
/// canónica debe seguir existiendo, ser la misma y seguir contenida. El
/// llamador la invoca DESPUÉS de leer/escribir; un swap concurrente se
/// convierte en error en vez de E/S silenciosa fuera de sitio.
fn revalidar_contencion(raiz: &Path, ruta_canonica: &Path) -> Result<(), Error> {
    let actual = std::fs::canonicalize(ruta_canonica).map_err(|_| {
        Error::NoEncontrado("La ruta desapareció durante la E/S (posible rename)".into())
    })?;
    if actual != ruta_canonica || !contiene(raiz, &actual) {
        return Err(Error::Sandbox(
            "La ruta cambió durante la E/S (posible swap): operación anulada".into(),
        ));
    }
    Ok(())
}

/// Raíz del sandbox (workspace). `new` la canonicaliza; si no existe se crea.
/// Ventana `[offset, offset+limite)` de líneas de un lector ya abierto y el
/// total del archivo (lee el resto solo para contarlo).
fn ventana_lineas(
    lector: std::io::BufReader<std::fs::File>,
    offset: usize,
    limite: usize,
) -> Result<(Vec<String>, usize), Error> {
    let mut lineas = lector.lines();
    let mut total = 0usize;
    let mut saltadas = 0usize;
    let mut recogidas: Vec<String> = Vec::with_capacity(limite);
    while let Some(siguiente) = lineas.next() {
        total += 1;
        let linea = siguiente
            .map_err(|error| Error::Validacion(format!("No se pudo leer línea: {error}")))?;
        if saltadas < offset - 1 {
            saltadas += 1;
        } else if recogidas.len() < limite {
            recogidas.push(linea);
        } else {
            // Ya completamos la ventana; solo contamos el resto.
            total += lineas.count();
            break;
        }
    }
    Ok((recogidas, total))
}

pub struct SandboxArchivos {
    raiz: PathBuf,
    /// [039A-3 P3] Puerto opcional de respaldo, inyectable por el consumidor
    /// tras construir el runtime (`registry.sandbox()` → `con_respaldo`).
    /// Interior-mutable para no cambiar la API de `escribir` ni exigir `&mut`
    /// en todos los llamadores (tools, plan, todo). `None` → no-op.
    respaldo: Mutex<Option<Arc<dyn RespaldoArchivos>>>,
}

impl SandboxArchivos {
    /// Crea el sandbox sobre `raiz` (la canonicaliza; error si no se puede).
    pub fn nuevo(raiz: impl Into<PathBuf>) -> Result<Self, Error> {
        let raiz = raiz.into();
        std::fs::create_dir_all(&raiz).map_err(|error| {
            Error::Validacion(format!("No se pudo crear el workspace: {error}"))
        })?;
        let canonica = std::fs::canonicalize(&raiz)
            .map_err(|error| Error::Validacion(format!("Workspace no accesible: {error}")))?;
        Ok(Self {
            raiz: canonica,
            respaldo: Mutex::new(None),
        })
    }

    /// [039A-3 P3] Inyecta (o retira, con `None`) el puerto de respaldo. No-op
    /// por defecto; solo el consumidor que quiera vault lo llama, una vez tras
    /// construir el runtime. La exclusión de `.glory-harness/` (§6.4) impide
    /// que el agente escriba bajo su propio vault.
    pub fn con_respaldo(&self, respaldo: Option<Arc<dyn RespaldoArchivos>>) {
        if let Ok(mut r) = self.respaldo.lock() {
            *r = respaldo;
        }
    }

    /// Resuelve una ruta relativa al workspace y valida que quede DENTRO.
    /// Devuelve la ruta canónica (resuelve junctions/symlinks y `..`).
    /// [139A-8 F5n/S7] Delega en [`contener_en_raiz`], la única validación.
    pub fn resolver(&self, relativa: &str) -> Result<PathBuf, Error> {
        if relativa.trim().is_empty() {
            return Err(Error::Validacion("Ruta vacía".into()));
        }
        contener_en_raiz(&self.raiz, relativa)
    }

    /// Ruta canónica del workspace (para búsquedas y lectura de directorios).
    #[must_use]
    pub fn raiz(&self) -> &Path {
        &self.raiz
    }

    /// Ruta absoluta presentable de un archivo relativo al workspace, para los
    /// resúmenes de las tools: `canonicalize` deja el prefijo verbatim de
    /// Windows (`\\?\`); se quita para mostrar la ruta completa limpia.
    pub fn ruta_presentable(&self, relativa: &str) -> String {
        let mut completa = self.raiz.clone();
        completa.push(relativa);
        let s = completa.to_string_lossy();
        let sin_prefijo = s.strip_prefix(r"\\?\").unwrap_or(&s);
        sin_prefijo.to_string()
    }

    /// ¿La ruta (relativa) es un secreto que el agente no puede leer?
    pub fn es_secreto(&self, relativa: &str) -> bool {
        let normalizada = relativa
            .replace('\\', "/")
            .trim_start_matches("./")
            .to_string();
        let segmentos: Vec<&str> = normalizada.split('/').collect();
        /* [039A-3 P3 §6.4] `.glory-harness/` (vault de respaldos del harness)
         * es zona interna BLOQUEADA: si el agente pudiera escribir ahí podría
         * envenenar sus propios respaldos, y leerlos contaminaría su contexto
         * con bytes binarios/duplicados. Primera comprobación (antes que los
         * secretos de archivo) porque es un directorio de infraestructura. */
        if let Some(primero) = segmentos.first() {
            /* `segmentos` ya no contiene '/' (split previo): basta comparar el
             * primer segmento. Un archivo llamado `.glory-harness-copia.txt`
             * en un subdirectorio NO es la zona (primer segmento distinto). */
            if primero.eq_ignore_ascii_case(".glory-harness") {
                return true;
            }
        }
        if let Some(archivo) = segmentos.last() {
            let nombre = archivo.to_ascii_lowercase();
            if SECRET_SEGMENTS
                .iter()
                .any(|s| nombre == *s || nombre.ends_with(&format!(".{s}")))
            {
                return true;
            }
            if SECRET_EXTENSIONES.iter().any(|ext| {
                Path::new(&nombre)
                    .extension()
                    .map(|e| e.to_string_lossy().eq_ignore_ascii_case(ext))
                    .unwrap_or(false)
            }) {
                return true;
            }
            if SECRET_PREFIJOS
                .iter()
                .any(|p| nombre.ends_with(&p.trim_start_matches('*')))
            {
                return true;
            }
        }
        // `.git/` completo es secreto (config, objetos, credenciales).
        segmentos.first() == Some(&".git")
    }

    /// Lee un archivo del workspace con límite de tamaño (truncado con aviso).
    pub fn leer(&self, relativa: &str, max_bytes: usize) -> Result<(String, bool), Error> {
        if self.es_secreto(relativa) {
            return Err(Error::Sandbox(
                "El archivo está en la lista negra de secretos y no se puede leer".into(),
            ));
        }
        let ruta = self.resolver(relativa)?;
        let datos = std::fs::read(&ruta)
            .map_err(|error| Error::NoEncontrado(format!("No se pudo leer: {error}")))?;
        /* [139A-8 F5n/K8] Re-chequeo post-lectura: un rename/swap entre
         * `resolver` y `read` se convierte en error, no en lectura ajena. */
        revalidar_contencion(&self.raiz, &ruta)?;
        let truncado = datos.len() > max_bytes;
        let contenido = String::from_utf8_lossy(&datos[..datos.len().min(max_bytes)]).to_string();
        Ok((contenido, truncado))
    }

    /// Lee una ventana de líneas (1-based) del archivo, materializando solo el
    /// rango pedido (plan 318A-16 F4). Devuelve el texto del rango, el total de
    /// líneas del archivo y si quedan más líneas después del rango.
    /// Fail-closed: `offset` 0 o mayor que el total de líneas es error, salvo
    /// archivo vacío con `offset` 1 (ventana vacía válida).
    pub fn leer_rango_lineas(
        &self,
        relativa: &str,
        offset: usize,
        limite: usize,
    ) -> Result<(String, usize, bool), Error> {
        if offset == 0 || limite == 0 {
            return Err(Error::Argumentos(
                "offset_linea >= 1 y limite_lineas >= 1".into(),
            ));
        }
        if self.es_secreto(relativa) {
            return Err(Error::Sandbox(
                "El archivo está en la lista negra de secretos y no se puede leer".into(),
            ));
        }
        let ruta = self.resolver(relativa)?;
        let archivo = std::fs::File::open(&ruta)
            .map_err(|error| Error::NoEncontrado(format!("No se pudo leer: {error}")))?;
        /* [139A-8 F5n/K8] El rango se materializa del handle ya abierto; se
         * re-chequea al terminar para no contar líneas de un archivo
         * swapeado a mitad de lectura. */
        let lector = std::io::BufReader::new(archivo);
        let (recogidas, total) = ventana_lineas(lector, offset, limite)?;
        if offset > total && total != 0 {
            return Err(Error::Argumentos(format!(
                "offset_linea {offset} fuera de rango: el archivo tiene {total} líneas"
            )));
        }
        if offset > 1 && total == 0 {
            return Err(Error::Argumentos(
                "offset_linea fuera de rango: el archivo está vacío".into(),
            ));
        }
        let fin_rango = offset + recogidas.len() - 1;
        let hay_mas = fin_rango < total;
        revalidar_contencion(&self.raiz, &ruta)?;
        Ok((recogidas.join("\n"), total, hay_mas))
    }

    /// Escribe un archivo (crea directorios intermedios). Solo archivos.
    ///
    /// [039A-3 P3] Antes de escribir invoca el hook opcional de respaldo
    /// (trait `RespaldoArchivos`) con la `relativa` **ya validada** y el
    /// contenido previo **completo en bytes** (decisión §6.5: leer el archivo
    /// existente con `std::fs::read`, nunca el string truncado que las tools
    /// usan para el diff — restaurar un archivo >1 MB con el previo truncado
    /// produciría un archivo corrupto). El hook es no-op por defecto y su
    /// fallo NO tumba la escritura (fail-open con log: el respaldo es
    /// observación, no contrato del turno).
    pub fn escribir(&self, relativa: &str, contenido: &str) -> Result<PathBuf, Error> {
        if self.es_secreto(relativa) {
            return Err(Error::Sandbox(
                "El archivo está en la lista negra de secretos y no se puede escribir".into(),
            ));
        }
        let ruta = self.resolver_para_escribir(relativa)?;
        /* Ruta relativa CANÓNICA (separador `/`, sin `./`) derivada de la ruta
         * resuelta: el vault usa esta clave para el árbol `<hash>/<ruta>` y el
         * índice JSONL, independiente de cómo el llamador pasó la ruta (con
         * `./`, con `\`, etc.). */
        let relativa_limpia = ruta
            .strip_prefix(&self.raiz)
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| relativa.replace('\\', "/"));
        /* Previo completo en bytes (archivo existente o vacío si no existe).
         * Se captura ANTES de `create_dir_all`/`write` para que el respaldo
         * refleje el estado previo real. Fail-open: si la lectura falla por
         * un motivo distinto a "no existe", se continúa sin respaldar (un
         * fallo de respaldo no debe bloquear la escritura legítima). */
        let previo_bytes = std::fs::read(&ruta).unwrap_or_default();
        if let Some(respaldo) = self
            .respaldo
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
        {
            if let Err(error) = respaldo.respaldar(&relativa_limpia, &previo_bytes, contenido) {
                tracing::warn!(
                    %error,
                    %relativa,
                    "respaldo de archivo omitido (fail-open): la escritura continúa"
                );
            }
        }
        if let Some(parent) = ruta.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                Error::Validacion(format!("No se pudo crear directorios: {error}"))
            })?;
        }
        std::fs::write(&ruta, contenido)
            .map_err(|error| Error::Validacion(format!("No se pudo escribir: {error}")))?;
        /* [139A-8 F5n/K8] Re-chequeo post-escritura sobre el padre: si un
         * rename movió el directorio entre la validación y el `write`, la
         * operación se reporta como anulada en vez de silenciosa. */
        if let Some(padre) = ruta.parent() {
            revalidar_contencion(&self.raiz, padre)?;
        }
        Ok(ruta)
    }

    /// Resolución para escritura: la ruta puede no existir aún, así que se
    /// valida lexicográficamente (sin canonicalizar el archivo final; sí el
    /// padre si existe, para no escapar por junction del directorio).
    /// [139A-8 F5n/S7] Los checks de `..`/absoluta/contención usan la misma
    /// lógica que [`contener_en_raiz`]; [F5n/K8] si el destino YA existe y es
    /// un enlace, se deniega (escribir seguiría el enlace fuera del root).
    fn resolver_para_escribir(&self, relativa: &str) -> Result<PathBuf, Error> {
        let ruta = Path::new(relativa);
        if ruta.is_absolute() {
            return Err(Error::Sandbox("Solo rutas relativas al workspace".into()));
        }
        for componente in ruta.components() {
            if matches!(componente, Component::ParentDir) {
                return Err(Error::Sandbox("No se permiten rutas con '..'".into()));
            }
        }
        /* El padre debe quedar dentro (o ser el propio workspace). */
        let padre = self
            .raiz
            .join(ruta.parent().unwrap_or_else(|| Path::new("")));
        let padre_canonico = if padre.exists() {
            std::fs::canonicalize(&padre)
                .map_err(|error| Error::Validacion(format!("Directorio no accesible: {error}")))?
        } else {
            /* El padre no existe: validar lexicográficamente sobre la raíz
             * canónica (sin resolver, no hay junction posible en un dir nuevo). */
            padre
        };
        let dentro = contiene(&self.raiz, &padre_canonico);
        if !dentro {
            return Err(Error::Sandbox(
                "La ruta de escritura escapa del workspace".into(),
            ));
        }
        let destino = padre_canonico.join(
            ruta.file_name()
                .ok_or_else(|| Error::Validacion("La ruta no tiene nombre de archivo".into()))?,
        );
        /* [K8] Sobrescribir un enlace existente escribiría FUERA siguiendo el
         * enlace: se deniega aunque el padre sea válido. */
        rechazar_enlace(&destino, &self.raiz)?;
        Ok(destino)
    }
}

/// ¿`candidata` está dentro de `raiz`? Case-insensitive + prefijo con separador.
fn contiene(raiz: &Path, candidata: &Path) -> bool {
    let raiz_s = raiz.to_string_lossy().to_ascii_lowercase();
    let raiz_s = raiz_s.trim_end_matches(['/', '\\']).to_string();
    let candidata_s = candidata.to_string_lossy().to_ascii_lowercase();
    candidata_s == raiz_s
        || candidata_s
            .strip_prefix(&raiz_s)
            .map(|resto| resto.starts_with(['/', '\\']))
            .unwrap_or(false)
}

#[cfg(test)]
mod pruebas;
