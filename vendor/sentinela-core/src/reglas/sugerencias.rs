/*! Arreglo recomendado por regla: una frase que dice qué hacer, no qué está mal.

[por que aquí y no en cada regla] La descripción ya vive en la regla; la sugerencia se repite en la
salida y en `sentinela explicar`. Tenerla en una tabla evita 50 archivos con un texto casi igual y
deja un solo sitio donde mejorar la redacción. Una regla nueva sin entrada recibe la genérica. */

/// Arreglo recomendado por nombre de regla.
///
/// [por que quita el sufijo] Las reglas de Rust se llaman `x-rs`; el arreglo es el mismo que el de
/// la regla universal equivalente, y el daño de duplicar el texto es que se desincroniza.
pub fn de(regla: &str) -> &'static str {
    match regla.strip_suffix("-rs").unwrap_or(regla) {
        "archivo-enorme" => "Divide por responsabilidad; el archivo no debe pasar de 450 líneas útiles.",
        "funcion-larga" => "Extrae una pieza con nombre propio (70 TS / 100 Rust).",
        "anidacion-excesiva" => "Devuelve pronto o extrae el bloque interno a una función.",
        "parametros-excesivos" => "Agrupa los parámetros en una estructura con nombre.",
        "directorio-abarrotado" => "Agrupa en subcarpetas por responsabilidad (máximo 12 archivos).",
        "error-silenciado" => "Propaga el error o regístralo con contexto; no dejes `catch {}`.",
        "error-enmascarado" => "No devuelvas éxito ante un fallo: propaga o marca el resultado como error.",
        "codigo-incompleto" => "Termina la implementación o quita el stub antes de dar la tarea por hecha.",
        "archivo-truncado" => "Reescribe el archivo completo (o restaura su última versión): un archivo cortado no compila ni parsea.",
        "emoji-en-codigo" => "Mueve el emoji a un recurso de texto, no al código fuente.",
        "git-add-all" => "Añade archivo por archivo: `git add <ruta>`.",
        "secreto-hardcodeado" => "Mueve la clave a una variable de entorno y rota la expuesta.",
        "secreto-en-log" => "No imprimas el valor: registra un identificador o un hash corto.",
        "sql-interpolado" => "Usa parámetros (`?` / `$1`); un identificador debe venir de una lista blanca.",
        "n-plus-1-query" => "Resuelve con un solo `IN (...)` o un `JOIN` en vez de N consultas.",
        "toctou-select-insert" => "Usa `INSERT ... ON CONFLICT` o una transacción con `SERIALIZABLE`.",
        "shell-interpolado" => "Pasa los datos como argumentos separados, nunca dentro del texto de la orden.",
        "shell-remoto-interpolado" => "Escapa cada dato con sh_quote o usa una lista blanca; nunca interpole texto remoto.",
        "html-sin-sanitizar" => "Escapa el valor o sanitízalo con la librería del proyecto.",
        "mime-type-cliente" => "No confíes en el `Content-Type` del cliente: detecta el tipo en el servidor.",
        "cors-abierto" => "Configura los orígenes permitidos por entorno; si la lista está vacía, falla cerrado.",
        "permisos-inseguros-shell" => "Usa permisos mínimos (755/750 dirs, 644/600 archivos) con dueño explícito.",
        "tauri-seguridad" => "Declara una CSP estricta, quita withGlobalTauri y limita las capabilities por webview.",
        "eval-en-codigo" => "No ejecutes texto como código: usa una tabla de operaciones permitidas o `JSON.parse`.",
        "lock-a-traves-await" => "Suelta el candado antes del `await` (acota el bloque con llaves).",
        "block-en-async" => "Mueve el trabajo bloqueante a `spawn_blocking` o a un worker.",
        "rusqlite-bloqueante-en-async" => "Envuelve la consulta en `spawn_blocking` o usa `sqlx`.",
        "clone-bajo-lock" => "Clona fuera del candado o comparte con `Arc`.",
        "path-join-sin-canonicalize" => "Canonicaliza y comprueba que el resultado sigue dentro de la base.",
        "axum-ruta-sintaxis" => "Usa la sintaxis de axum 0.7: `/recurso/{id}`, no `/recurso/:id`.",
        "handler-accede-bd" => "Inyecta el estado por `State` y no abras conexiones dentro del handler.",
        "ruta-post-sin-rate-limit" => "Añade límite de frecuencia a la ruta que escribe.",
        "sqlx-query-sin-macro" => "Usa `query!`/`query_as!` para validar el SQL al compilar.",
        "unsafe-sin-justificacion" => "Elimina el `unsafe` o escribe el comentario `// SAFETY:` con el motivo.",
        "panico-en-produccion" => "Devuelve el error con `?`/`unwrap_or`; el panic solo con invariante infalible documentado.",
        "resultado-ignorado" => "Maneja el error o escribe el motivo de ignorarlo (comentario de 15+ caracteres).",
        "cliente-http-por-llamada" => "Construye el cliente una vez (OnceLock/estado) con `.timeout(...)` y reutilízalo.", 
        "any-explicito" => "Tipa el valor; si es desconocido, usa `unknown` y valida.",
        "non-null-assertion-excesivo" => "Comprueba el nulo con un `if` o `?.` en vez de `!`.",
        "console-en-produccion" => "Usa el logger del proyecto; `console.log` solo en scripts.",
        "promise-sin-catch" => "Añade `catch` o `try/catch` alrededor del `await`.",
        "handler-sin-trycatch" => "Envuelve el manejador en `try/catch` y devuelve un error explícito.",
        "fetch-sin-timeout" => "Pasa `signal: AbortSignal.timeout(...)` a cada `fetch`.",
        "cola-sin-limite" => "Pon un tope a la cola y descarta o aplica contrapresión.",
        "usestate-excesivo" => "Agrupa el estado relacionado en un `useReducer` o un objeto.",
        "useeffect-sin-cleanup" => "Devuelve la función de limpieza del efecto.",
        "listen-sin-cleanup" => "Devuelve el `removeEventListener` del efecto.",
        "mutacion-directa-estado" => "Usa el setter o un objeto nuevo; no mutes el estado.",
        "update-optimista-sin-rollback" => "Guarda el estado anterior y restáuralo si la petición falla.",
        "zustand-sin-selector" => "Selecciona solo la porción: `useStore(s => s.campo)`.",
        "zustand-objeto-selector" => "Selecciona campos sueltos; un objeto nuevo fuerza un render por render.",
        "mixed-barrel-logic" => "Deja el barrel solo con `export`; mueve la lógica a su módulo.",
        "api-obsoleta" => "Usa `const`/`let` y `.slice`/`.substring`.",
        "css-var-indefinida" => "Define el token antes de usarlo o corrige el nombre.",
        "css-inline-prohibido" => "Pasa el estilo a una clase; para tokens usa `.style.setProperty('--x', ...)`.",
        "css-valor-hardcoded" => "Usa el token del proyecto en vez del valor literal.",
        "css-clase-huerfana" => "Quita la clase o úsala en algún componente.",
        "css-token-duplicado" => "Deja un solo token por valor.",
        "css-especificacion-diseno-local" => "Reutiliza la clase canónica del sistema de diseño; no recrees recetas visuales de componentes interactivos en CSS local.",
        "ui-primitiva-cruda" => "Usa el componente centralizado de esa primitiva o créalo en ui/ o componentes/ antes de repetir el HTML nativo.",
        "ui-primitiva-duplicada" => "Deja un único dueño de la primitiva y borra el envoltorio duplicado.",
        "ui-input-numerico-crudo" => "Usa la primitiva del proyecto (`primitivas/campo-numero.ts` o `primitivas/slider.ts`) en vez del input nativo.",
        "api-endpoint-faltante" => "Añade el endpoint a `openapi.json` o corrige la ruta.",
        "supresion-sin-justificacion" => "Escribe el motivo en el mismo comentario (`// por que: …`), con 15 caracteres o más.",
        "test-desactivado-o-vacio" => "Enciende la prueba o bórrala; si no puede correr, usa `#[ignore = \"motivo\"]`.",
        "import-circular" => "Rompe el ciclo: mueve la pieza compartida a un tercer módulo.",
        "fan-out-excesivo" => "Divide el archivo por responsabilidad y deja el orquestador con pocas dependencias.",
        "cast-doble-inseguro" => "Valida el valor (`zod`, `serde`) en vez de `as unknown as`.",
        "higiene-cargo" => "Fija versiones acotadas, revisa dependencias git y `path`, y deja los perfiles de compilacion en el workspace.",
        "carpeta-agente" => "Saca `Agente/` y `roadmap.md` del repo (`git rm -r --cached Agente roadmap.md`), déjalos locales e ignorados; si el repo es privado, registra una excepción motivada.",
        "git-push-aviso" => "Empuja pronto: `git push`.",
        "git-sin-push" => "Empuja antes de abrir otra vuelta: `git push`.",
        "git-sin-remoto" => "Añade un remoto (`git remote add origin <url>`) y empuja.",
        "md-largo" => "Compacta eliminando redundancias sin quitar lo importante o registra una supresión motivada.",
        _ => "Corrige lo que señala la regla; si es un falso positivo, añade `sentinela-ok(<regla>): <motivo>`.",
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn toda_regla_conocida_tiene_sugerencia_propia() {
        // Las reglas reales no deben caer en la genérica: se comprueba sobre la tabla de reglas.
        // SG-128: tambien las de arbol (DE_ARBOL), que bloquean igual que las demas.
        let conocidas = crate::reglas::TODAS.iter().map(|r| r.nombre())
            .chain(crate::reglas::DE_ARBOL.iter().copied());
        for regla in conocidas {
            let texto = super::de(regla);
            assert!(!texto.starts_with("Corrige lo que señala"), "falta sugerencia para {regla}");
        }
    }
}
