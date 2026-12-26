//! [V28] Integración opt-in de `sentinela-core` en el runtime.
//!
//! `sentinela-core` es puro y en memoria: la guardia de comandos (`PreToolUse`
//! en `comando`) y el análisis de archivos (`PostToolUse` en `file_write`/
//! `file_patch` y `Pre-Done` opcional) no tocan disco ni red. Toda la política
//! vive en `[sentinela]` de `glory-harness.toml` (o en `GLORY_HARNESS_CONFIG`),
//! con `habilitada = false` por defecto para que el harness base no cambie.

use std::path::{Path, PathBuf};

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
            max_tokens: 400,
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
        if !self.habilitada || !self.analizar_escrituras {
            return None;
        }
        let resultado = analizar_archivos_en_memoria(&[(ruta.to_owned(), contenido.to_owned())]);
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
mod pruebas {
    use super::*;

    #[test]
    fn por_defecto_esta_deshabilitada_y_no_engancha_nada() {
        let config = SentinelaConfig::default();
        assert!(!config.habilitada);
        assert!(config.evaluar_comando("git reset --hard").is_none());
        assert!(config
            .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n")
            .is_none());
    }

    #[test]
    fn parsea_seccion_sentinela_y_rechaza_desconocidos() {
        let config = SentinelaConfig::desde_toml(
            r#"
[sentinela]
habilitada = true
pre_done = true
max_tokens = 120
bloquear_pipas_shell = false

[[sentinela.reglas]]
binario = "docker"
motivo = "docker no está permitido"
sugerencia = "usa el wrapper del taller"
"#,
        )
        .expect("toml válido");
        assert!(config.habilitada);
        assert!(config.pre_done);
        assert_eq!(config.max_tokens, 120);
        assert!(!config.bloquear_pipas_shell);
        assert_eq!(config.reglas.len(), 1);
        assert_eq!(config.reglas[0].binario, "docker");

        let sin_seccion = SentinelaConfig::desde_toml("otra = 1\n").expect("sin sección");
        assert!(!sin_seccion.habilitada);

        assert!(SentinelaConfig::desde_toml("[sentinela]\nhabilitada = true\nmax_tokens = 0\n").is_err());
        assert!(SentinelaConfig::desde_toml("[sentinela]\nhabilitada = true\ncampo_raro = 1\n").is_err());
    }

    #[test]
    fn bloquea_comando_con_politica_y_respeta_interruptores() {
        let mut config = SentinelaConfig {
            habilitada: true,
            ..SentinelaConfig::default()
        };
        let bloqueo = config.evaluar_comando("git reset --hard HEAD~1").expect("bloquea");
        assert!(!bloqueo.motivo.is_empty());
        assert!(!bloqueo.sugerencia.is_empty());
        assert!(config.evaluar_comando("git status --short").is_none());

        config.bloquear_git_destructivo = false;
        assert!(config.evaluar_comando("git reset --hard HEAD~1").is_none());

        config.bloquear_comandos = false;
        assert!(config.evaluar_comando("git reset --hard HEAD~1").is_none());

        let mut con_regla = SentinelaConfig {
            habilitada: true,
            reglas: vec![ReglaComandoConfig {
                binario: "docker".into(),
                motivo: "docker no está permitido".into(),
                sugerencia: "usa el wrapper".into(),
            }],
            ..SentinelaConfig::default()
        };
        let bloqueo = con_regla.evaluar_comando("docker ps").expect("regla configurable");
        assert_eq!(bloqueo.motivo, "docker no está permitido");
        con_regla.habilitada = false;
        assert!(con_regla.evaluar_comando("docker ps").is_none());
    }

    #[test]
    fn analiza_escritura_y_devuelve_aviso_compacto() {
        let config = SentinelaConfig {
            habilitada: true,
            ..SentinelaConfig::default()
        };
        let aviso = config
            .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n// TODO: validar\n")
            .expect("hallazgos");
        assert!(aviso.contains("panico-en-produccion-rs"), "{aviso}");
        assert!(aviso.contains("codigo-incompleto"), "{aviso}");
        assert!(config
            .analizar_archivo("src/limpio.rs", "pub fn suma(a: i32, b: i32) -> i32 { a + b }\n")
            .is_none());

        let sin_analisis = SentinelaConfig {
            habilitada: true,
            analizar_escrituras: false,
            ..SentinelaConfig::default()
        };
        assert!(sin_analisis
            .analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n")
            .is_none());
    }

    #[test]
    fn analiza_varios_archivos_y_mide_menos_de_5ms() {
        let config = SentinelaConfig {
            habilitada: true,
            ..SentinelaConfig::default()
        };
        let archivos = vec![
            ("src/a.rs".to_owned(), "pub fn f() { let x = 1; x.unwrap(); }\n".to_owned()),
            ("src/b.ts".to_owned(), "export function f(x: any) { console.log(x); }\n".to_owned()),
        ];
        let aviso = config.analizar_archivos(&archivos).expect("hallazgos");
        assert!(aviso.contains("src/a.rs"), "{aviso}");
        assert!(aviso.contains("src/b.ts"), "{aviso}");

        let inicio = std::time::Instant::now();
        for _ in 0..20 {
            let _ = config.analizar_archivo("src/a.rs", "pub fn f() { let x = 1; x.unwrap(); }\n");
        }
        let media_ms = inicio.elapsed().as_secs_f64() * 1000.0 / 20.0;
        assert!(media_ms < 5.0, "media {media_ms:.2} ms por archivo");
    }

    #[test]
    fn override_textual_activa_y_desactiva() {
        let mut config = SentinelaConfig::default();
        config.aplicar_override("1");
        assert!(config.habilitada);
        config.aplicar_override("off");
        assert!(!config.habilitada);
        config.aplicar_override("otro");
        assert!(!config.habilitada);
    }

    #[test]
    fn carga_archivo_y_ignora_errores_sin_romper() {
        let dir = std::env::temp_dir().join(format!(
            "gh-sentinela-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("tmp");
        let ruta = dir.join(ARCHIVO_CONFIG);
        std::fs::write(&ruta, "[sentinela]\nhabilitada = true\npre_done = true\n").expect("write");
        let config = SentinelaConfig::cargar_archivo(&ruta);
        assert!(config.habilitada);
        assert!(config.pre_done);

        let rota = dir.join("rota.toml");
        std::fs::write(&rota, "[sentinela]\nhabilitada = true\ncampo_raro = 1\n").expect("write");
        let config = SentinelaConfig::cargar_archivo(&rota);
        assert!(!config.habilitada, "config inválida deja default seguro");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
