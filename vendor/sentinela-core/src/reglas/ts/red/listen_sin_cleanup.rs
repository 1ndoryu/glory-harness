/*! `listen-sin-cleanup`: un servidor o un emisor que escucha para siempre.

[por que no lo cubre `useeffect-sin-cleanup`] Aquel es de React; este es de Node y de cualquier
objeto emisor: `app.listen`, `server.on('error')`, `emitter.on(...)`, `process.on(...)`. En un
archivo de arranque una suscripción sin retirar es correcta (vive lo que el proceso), por eso se
exime el punto de entrada.

Se marca cuando el archivo escucha y **nunca** retira (`off`/`removeListener`/`removeAllListeners`
en cualquier parte), y solo si el archivo no es el arranque del proceso. */

use std::sync::LazyLock;

use regex::Regex;

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo;
use crate::vista::Vista;

static ESCUCHA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"\.(on|addListener|once)\s*\(\s*['"`]"#)
});
static RETIRA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.(off|removeListener|removeAllListeners|removeEventListener)\s*\(")
});

/// Receptores que viven lo que dura una operación: un hijo, una petición o un socket sueltan sus
/// oyentes al terminar. Reclamarles un `off` es ruido, no una fuga.
static RECEPTOR_CORTO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(proc|child|proceso|hijo|subproceso|req|res|request|response|socket|ws)\s*\.\s*(on|once|addListener)\s*\(")
});

fn es_arranque(ruta: &str) -> bool {
    let norm = ruta.replace('\\', "/").to_ascii_lowercase();
    let archivo = norm.rsplit('/').next().unwrap_or("");
    // Un script de `scripts/` vive lo que dura la orden: sus `process.once('SIGTERM')` son suyos.
    norm.starts_with("scripts/") || norm.contains("/scripts/")
        || ["main.ts", "main.js", "index.ts", "index.js", "server.ts", "server.js", "app.ts", "app.js"]
            .contains(&archivo)
}

/// ¿Se llama en algún punto a una función guardada al suscribirse (`const unsub = x.on(…)`)?
fn llama_al_retorno(lineas: &[&str]) -> bool {
    let guardados: Vec<String> = lineas.iter()
        .filter_map(|l| {
            let resto = l.trim_start().strip_prefix("const ").or_else(|| l.trim_start().strip_prefix("let "))?;
            let (nombre, valor) = resto.split_once('=')?;
            let nombre = nombre.trim().trim_end_matches(':').trim();
            let suscribe = valor.contains(".on(") || valor.contains(".once(") || valor.contains("addListener(");
            (suscribe && !nombre.is_empty()).then(|| nombre.to_owned())
        })
        .collect();
    guardados.iter().any(|n| {
        let llamada = format!("{n}(");
        lineas.iter().any(|l| l.contains(&llamada))
    })
}

pub struct ListenSinCleanup;

impl Regla for ListenSinCleanup {
    fn nombre(&self) -> &'static str { "listen-sin-cleanup" }
    fn familia(&self) -> Familia { Familia::Ts }
    fn descripcion(&self) -> &'static str { "Suscripción a eventos que nunca se retira" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        if es_arranque(ruta) { return Vec::new(); }
        let (Some(escucha), Some(retira)) = (ESCUCHA.as_ref(), RETIRA.as_ref()) else { return Vec::new() };
        let e = vista.estructura(ruta);
        let lineas = apoyo::lineas_codigo(vista);
        // Si el archivo retira en algún sitio, se da por manejado: contar pares exigiría flujo real.
        // Retirar también es llamar al retorno guardado (`unsubNotif()`), que es como se desuscribe
        // un `wsService.on(...)`.
        if apoyo::alguna(&lineas, 0, lineas.len().saturating_sub(1), retira) { return Vec::new(); }
        if llama_al_retorno(&lineas) { return Vec::new(); }
        lineas.iter().enumerate()
            .filter(|(i, l)| {
                let ln = i + 1;
                let corto = RECEPTOR_CORTO.as_ref().is_some_and(|r| r.is_match(l));
                !e.en_test(ln) && !corto && !apoyo::es_definicion_de_patron(l) && escucha.is_match(l)
                    && !apoyo::suprimida(ruta, vista, self.nombre(), ln)
            })
            .map(|(i, _)| Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "suscripción sin retirada; guarda el retorno y llama a `off`"))
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::regla::Regla;

    fn cuenta(ruta: &str, texto: &str) -> usize {
        ListenSinCleanup.analizar(ruta, &Vista::nueva(crate::lenguaje::Lenguaje::Ts, texto.to_owned())).len()
    }

    /// Llamar al retorno guardado (`unsub()`) ya retira la suscripción.
    #[test]
    fn el_retorno_guardado_que_se_llama_cuenta_como_retirada() {
        let limpio = "const unsub = wsService.on('x', f);\nfunction fin() {\n  unsub();\n}\n";
        assert_eq!(cuenta("src/hooks/useX.ts", limpio), 0);
        let sucio = "const unsub = wsService.on('x', f);\nfunction fin() {\n  console.log(1);\n}\n";
        assert_eq!(cuenta("src/hooks/useX.ts", sucio), 1);
    }
}
