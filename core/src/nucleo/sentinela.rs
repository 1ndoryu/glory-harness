//! [V28] Integración opt-in de `sentinela-core` en el runtime.
//!
//! `sentinela-core` es puro y en memoria: la guardia de comandos (`PreToolUse`
//! en `comando`) y el análisis de archivos (`PostToolUse` en `file_write`/
//! `file_patch` y `Pre-Done` opcional) no tocan disco ni red. Toda la política
//! vive en `[sentinela]` de `glory-harness.toml` (o en `GLORY_HARNESS_CONFIG`),
//! con `habilitada = false` por defecto para que el harness base no cambie.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sentinela_core::hallazgo::Hallazgo;
use sentinela_core::motor::Resultado;
use sentinela_core::{
    analizar_archivos_en_memoria, evaluar_comando_portatil_con, formatear_para_agente,
    BloqueoPortatil, PoliticaGuardia, ReglaComando,
};
use serde::{Deserialize, Serialize};

/// Nombre del archivo de configuración que se busca en el workspace o en el cwd.
pub const ARCHIVO_CONFIG: &str = "glory-harness.toml";

/// Regla de comando configurable (primer token efectivo del comando).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReglaComandoConfig {
    pub binario: String,
    pub motivo: String,
    pub sugerencia: String,
}

/// Configuración `[sentinela]` de `glory-harness`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SentinelaConfig {
    /// Opt-in: sin `habilitada = true` (o `--sentinela`) no se engancha nada.
    pub habilitada: bool,
    /// `PreToolUse` en la tool `comando`.
    pub bloquear_comandos: bool,
    /// `PostToolUse` en `file_write`/`file_patch`.
    pub analizar_escrituras: bool,
    /// Aviso final opcional antes de `Done` con los hallazgos pendientes.
    pub pre_done: bool,
    /// Presupuesto de salida de `formatear_para_agente` (4 bytes/token).
    /// [V64] 140 por defecto (antes 400): el aviso cabe en un bloque breve y no
    /// desplaza el contexto de la edición.
    pub max_tokens: usize,
    pub bloquear_git_destructivo: bool,
    pub bloquear_borrado_raiz: bool,
    pub bloquear_pipas_shell: bool,
    pub reglas: Vec<ReglaComandoConfig>,
}

impl Default for SentinelaConfig {
    fn default() -> Self {
        Self {
            habilitada: false,
            bloquear_comandos: true,
            analizar_escrituras: true,
            pre_done: false,
            max_tokens: 140,
            bloquear_git_destructivo: true,
            bloquear_borrado_raiz: true,
            bloquear_pipas_shell: true,
            reglas: Vec::new(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct DocumentoConfig {
    #[serde(default)]
    sentinela: Option<SentinelaConfig>,
}

impl SentinelaConfig {
    /// Parsea un TOML con sección `[sentinela]`. Un archivo sin la sección deja
    /// la integración deshabilitada (default seguro).
    pub fn desde_toml(texto: &str) -> Result<Self, String> {
        let documento: DocumentoConfig =
            toml::from_str(texto).map_err(|e| format!("config [sentinela] inválida: {e}"))?;
        let config = documento.sentinela.unwrap_or_default();
        if config.max_tokens == 0 {
            return Err("config [sentinela] inválida: max_tokens debe ser > 0".into());
        }
        Ok(config)
    }

    /// Carga `glory-harness.toml` desde `GLORY_HARNESS_CONFIG`, el workspace o
    /// el cwd (en ese orden). Un error de lectura/parseo se registra y deja el
    /// default deshabilitado: nunca rompe el arranque del harness.
    pub fn cargar_para_workspace(workspace: Option<&Path>) -> Self {
        if let Some(ruta) = std::env::var_os("GLORY_HARNESS_CONFIG") {
            return Self::cargar_archivo(Path::new(&ruta));
        }
        if let Some(ws) = workspace {
            let ruta = ws.join(ARCHIVO_CONFIG);
            if ruta.is_file() {
                return Self::cargar_archivo(&ruta);
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            let ruta = cwd.join(ARCHIVO_CONFIG);
            if ruta.is_file() {
                return Self::cargar_archivo(&ruta);
            }
        }
        Self::default()
    }

    /// Carga un archivo concreto; los errores se registran y devuelven default.
    pub fn cargar_archivo(ruta: &Path) -> Self {
        let texto = match std::fs::read_to_string(ruta) {
            Ok(texto) => texto,
            Err(error) => {
                tracing::warn!(ruta = %ruta.display(), %error, "no se pudo leer config [sentinela]");
                return Self::default();
            }
        };
        match Self::desde_toml(&texto) {
            Ok(config) => config,
            Err(error) => {
                tracing::warn!(ruta = %ruta.display(), %error, "config [sentinela] ignorada");
                Self::default()
            }
        }
    }

    /// Aplica un override textual (`1/true/on/si` o `0/false/off/no`); los
    /// valores desconocidos se ignoran (fail-closed al valor actual).
    pub fn aplicar_override(&mut self, valor: &str) {
        match valor.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "on" | "si" | "sí" => self.habilitada = true,
            "0" | "false" | "off" | "no" => self.habilitada = false,
            _ => {}
        }
    }

    /// `--sentinela` / `--sin-sentinela` llegan por `GLORY_SENTINELA` y pisan
    /// el valor del archivo (A/B explícito en una corrida).
    pub fn aplicar_override_entorno(&mut self) {
        if let Ok(valor) = std::env::var("GLORY_SENTINELA") {
            self.aplicar_override(&valor);
        }
    }

    /// Traduce la configuración a la política pura de `sentinela-core`.
    pub fn politica(&self) -> PoliticaGuardia {
        PoliticaGuardia {
            bloquear_git_destructivo: self.bloquear_git_destructivo,
            bloquear_borrado_raiz: self.bloquear_borrado_raiz,
            bloquear_pipas_shell: self.bloquear_pipas_shell,
            reglas: self
                .reglas
                .iter()
                .map(|r| ReglaComando {
                    binario: r.binario.clone(),
                    motivo: r.motivo.clone(),
                    sugerencia: r.sugerencia.clone(),
                })
                .collect(),
        }
    }

    /// `PreToolUse` de `comando`: `None` si está deshabilitado o el comando es
    /// aceptable; `Some` con motivo y sugerencia exacta si se bloquea.
    pub fn evaluar_comando(&self, comando: &str) -> Option<BloqueoPortatil> {
        if !self.habilitada || !self.bloquear_comandos {
            return None;
        }
        evaluar_comando_portatil_con(comando, &self.politica())
    }

    /// `PostToolUse`/`Pre-Done`: analiza un archivo en memoria y devuelve el
    /// aviso compacto para el agente, o `None` si no hay hallazgos.
    pub fn analizar_archivo(&self, ruta: &str, contenido: &str) -> Option<String> {
        let mut turno = SentinelaTurno::default();
        self.analizar_archivo_con(ruta, contenido, None, &mut turno)
            .map(|aviso| aviso.texto)
            .filter(|texto| !texto.trim().is_empty())
    }

    /// [V64] `PostToolUse` acotado: solo hallazgos de las líneas tocadas
    /// (`tocadas` = líneas del archivo nuevo; `None` = todas), sin repetir los
    /// ya mostrados en el turno (`turno`), y cuenta cuántos se resolvieron.
    pub fn analizar_archivo_con(
        &self,
        ruta: &str,
        contenido: &str,
        tocadas: Option<&HashSet<usize>>,
        turno: &mut SentinelaTurno,
    ) -> Option<AvisoSentinela> {
        if !self.habilitada || !self.analizar_escrituras {
            return None;
        }
        let resultado = analizar_archivos_en_memoria(&[(ruta.to_owned(), contenido.to_owned())]);
        let resueltos = turno.resolver(ruta, &resultado.hallazgos);
        let nuevos: Vec<Hallazgo> = resultado
            .hallazgos
            .iter()
            .filter(|h| tocadas.is_none_or(|lineas| lineas.contains(&h.linea)))
            .filter(|h| turno.anotar(ruta, h))
            .cloned()
            .collect();
        let mostrados = nuevos.len() as u32;
        if nuevos.is_empty() {
            return Some(AvisoSentinela {
                texto: String::new(),
                mostrados: 0,
                resueltos,
            });
        }
        // Mismo formato que `formatear_para_agente`, pero solo con los nuevos.
        let mut filtrado = Resultado::default();
        filtrado.escaneados = resultado.escaneados.clone();
        filtrado.hallazgos = nuevos;
        let texto = formatear_para_agente(&filtrado, self.max_tokens);
        Some(AvisoSentinela {
            texto,
            mostrados,
            resueltos,
        })
    }

    /// Analiza varios archivos tocados en el turno (para `Pre-Done`).
    pub fn analizar_archivos(&self, archivos: &[(String, String)]) -> Option<String> {
        if !self.habilitada || !self.analizar_escrituras || archivos.is_empty() {
            return None;
        }
        let resultado = analizar_archivos_en_memoria(archivos);
        if resultado.hallazgos.is_empty() {
            return None;
        }
        let texto = formatear_para_agente(&resultado, self.max_tokens);
        if texto.trim().is_empty() {
            None
        } else {
            Some(texto)
        }
    }
}

/// [V64] Estado del hook de sentinela dentro de un turno: claves `linea:regla` ya mostradas por
/// archivo. Evita repetir el mismo aviso en cada edición y permite contar los hallazgos corregidos.
#[derive(Debug, Default)]
pub struct SentinelaTurno {
    vistos: HashMap<String, HashSet<String>>,
}

impl SentinelaTurno {
    /// Clave estable de un hallazgo dentro de su archivo.
    fn clave(h: &Hallazgo) -> String {
        format!("{}:{}", h.linea, h.regla)
    }

    /// [V69] Clave del archivo dentro del turno: separadores `/` y sin `./` inicial. El mismo
    /// archivo escrito como `./a/b.py` y `a\b.py` comparte contador (antes repetía el aviso y
    /// no contaba los resueltos).
    fn ruta_normalizada(ruta: &str) -> String {
        let mut normal = ruta.replace('\\', "/");
        while let Some(resto) = normal.strip_prefix("./") {
            normal = resto.to_owned();
        }
        normal
    }

    /// ¿Es nuevo en el turno? Lo anota si lo es.
    fn anotar(&mut self, ruta: &str, h: &Hallazgo) -> bool {
        let clave = Self::ruta_normalizada(ruta);
        self.vistos.entry(clave).or_default().insert(Self::clave(h))
    }

    /// Hallazgos vistos antes en `ruta` que ya no están en `actuales`: se quitan y se cuentan.
    fn resolver(&mut self, ruta: &str, actuales: &[Hallazgo]) -> u32 {
        let clave = Self::ruta_normalizada(ruta);
        let Some(vistos) = self.vistos.get_mut(&clave) else {
            return 0;
        };
        let ahora: HashSet<String> = actuales.iter().map(Self::clave).collect();
        let antes = vistos.len();
        vistos.retain(|clave| ahora.contains(clave));
        (antes - vistos.len()) as u32
    }
}

/// [V64] Aviso compacto de una edición y sus cuentas para la telemetría.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AvisoSentinela {
    pub texto: String,
    pub mostrados: u32,
    pub resueltos: u32,
}

/// [V64] Líneas del archivo nuevo que toca un diff de `diff_lineas` (`@@ -a,ca +b,cb @@` con
/// líneas ` `, `-` y `+`): solo las `+`. `None` si el diff no trae hunks (p. ej. el aviso de
/// archivo demasiado grande): sin datos para filtrar, se enseña todo.
pub fn lineas_tocadas(diff: &str) -> Option<HashSet<usize>> {
    let mut tocadas = HashSet::new();
    let mut nueva: Option<usize> = None;
    let mut hunks = 0usize;
    for linea in diff.lines() {
        if let Some(resto) = linea.strip_prefix("@@ ") {
            // `@@ -a,ca +b,cb @@` → tras `+`, `b` (línea inicial del lado nuevo).
            let tras = resto.split_once('+').and_then(|(_, r)| r.split_whitespace().next());
            let inicio = tras.and_then(|r| r.split(',').next()).and_then(|n| n.parse::<usize>().ok());
            if let Some(b) = inicio {
                hunks += 1;
                nueva = Some(b);
            }
            continue;
        }
        let Some(n) = nueva.as_mut() else { continue };
        match linea.as_bytes().first() {
            Some(b'+') => {
                tocadas.insert(*n);
                *n += 1;
            }
            Some(b' ') => *n += 1,
            _ => {}
        }
    }
    (hunks > 0).then_some(tocadas)
}

/// Ruta de configuración usada por el CLI (expuesta para diagnóstico/tests).
pub fn ruta_config_workspace(workspace: Option<&Path>) -> Option<PathBuf> {
    if let Some(ruta) = std::env::var_os("GLORY_HARNESS_CONFIG") {
        return Some(PathBuf::from(ruta));
    }
    if let Some(ws) = workspace {
        let ruta = ws.join(ARCHIVO_CONFIG);
        if ruta.is_file() {
            return Some(ruta);
        }
    }
    std::env::current_dir()
        .ok()
        .map(|cwd| cwd.join(ARCHIVO_CONFIG))
        .filter(|ruta| ruta.is_file())
}

#[cfg(test)]
#[path = "pruebas_sentinela.rs"]
mod pruebas;
