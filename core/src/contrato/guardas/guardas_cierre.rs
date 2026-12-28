/*! [V44] Guarda de cierre sin edición: el modelo termina con un resumen que
 * aplaza el trabajo ("lo hago en el próximo turno") o afirma haber editado
 * sin haber ejecutado ninguna herramienta de edición en el turno. Evidencia:
 * dogfooding V25 (`C:/tmp/v25/dogfood2.json`): 6 lecturas y un resumen con
 * "PENDIENTE / SIGUIENTE PASO / Si quieres, lo hago en el próximo turno".
 *
 * Módulo puro y determinista (sin I/O): el runtime lo aplica al cerrar el
 * turno y los tests no necesitan proveedor ni red. */

use super::{normalizar, texto_vacio, GuardasTurno};

/// [V44] Normaliza para comparar frases: minúsculas, sin acentos y con
/// blancos colapsados. El modelo alterna "próximo" y "proximo" según el
/// proveedor; ambas formas deben disparar la misma guarda.
fn normalizar_sin_acentos(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    for c in texto.chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            _ => c,
        };
        salida.push(c);
    }
    normalizar(&salida)
}

/// Frases con las que el modelo aplaza el trabajo al próximo turno o deja
/// los cambios como pendientes sin aplicarlos (evidencia V25: dogfooding
/// `C:/tmp/v25/dogfood2.json`, 6 lecturas y "Si quieres, lo hago en el
/// próximo turno").
const FRASES_APLAZO: &[&str] = &[
    "proximo turno",
    "siguiente turno",
    "en la proxima",
    "en el proximo",
    "si quieres, lo hago",
    "si quieres lo hago",
    "si deseas, lo hago",
    "si quieres, lo aplico",
    "si quieres lo aplico",
    "puedo hacerlo",
    "puedo aplicarlo",
    "puedo implementarlo",
    "puedo continuar",
    "quedo a la espera",
    "dime si quieres",
    "avisame",
    "no llegue a editar",
    "no llegue a aplicar",
    "no llegue a modificar",
    "no aplique",
    "no edite",
    "no modifique",
    "sin editar",
    "sin aplicar",
    "pendiente de aplicar",
    "pendiente de editar",
    "falta aplicar",
    "falta editar",
    "falta implementar",
    "falta anadir",
    "falta agregar",
    "next turn",
    "if you want",
    "let me know",
    "i can apply",
    "i can do",
    "would you like me to",
    "shall i",
    "not yet applied",
    "pending to apply",
    "i didn't edit",
    "i did not edit",
    "didn't apply",
    "did not apply",
    // [V53] Confirmaciones y anuncios de cambio sin aplicarlo: el modelo real
    // (opencode-go/hy4-flash, dogfood V53) cerró con «Voy a modificar ... ¿Confirmas
    // los cambios?» y «¿Confirmas que aplique estos cambios?» tras un `file_patch`
    // fallido, sin editar; la guarda V44 no lo detectaba.
    "confirmas",
    "confirmame",
    "confirmo los cambios",
    "confirmo el cambio",
    "quieres que lo aplique",
    "quieres que aplique",
    "quieres que lo haga",
    "quieres que haga",
    "quieres que lo implemente",
    "quieres que implemente",
    "quieres que lo corrija",
    "quieres que corrija",
    "quieres que lo edite",
    "quieres que edite",
    "quieres que lo anada",
    "quieres que anada",
    "quieres que continue",
    "quieres que siga",
    "quieres que proceda",
    "te lo aplico",
    "te lo hago",
    "te lo implemento",
    "te lo corrijo",
    "te lo edito",
    "te lo anado",
    "lo aplico",
    "lo hago",
    "lo implemento",
    "lo corrijo",
    "lo edito",
    "lo anado",
    "aplico los cambios",
    "procedo a aplicar",
    "procedo a editar",
    "procedo a implementar",
    "procedo con los cambios",
    "voy a aplicar",
    "voy a editar",
    "voy a modificar",
    "voy a implementar",
    "voy a anadir",
    "voy a corregir",
    "voy a crear",
    "voy a escribir",
    "voy a cambiar",
    "voy a actualizar",
    "voy a arreglar",
    "esperando confirmacion",
    "esperando tu confirmacion",
    "a la espera de confirmacion",
    "a la espera de tu confirmacion",
    "en espera de confirmacion",
    "pendiente de confirmacion",
    "pendiente de tu confirmacion",
    "dime si lo aplico",
    "dime si aplico",
    "dime si lo hago",
    "dime si lo implemento",
    "dime si procedo",
    "dime si sigo",
    "dime si continuo",
    "dime si te lo aplico",
    "aplico los cambios?",
    "lo aplico?",
    "lo hago?",
    "lo implemento?",
    "procedo?",
    "sigo?",
    "continuo?",
    "te lo aplico?",
    "te lo hago?",
    "should i apply",
    "should i proceed",
    "should i go ahead",
    "shall i apply",
    "shall i proceed",
    "shall i go ahead",
    "do you want me to apply",
    "do you want me to proceed",
    "do you want me to go ahead",
    "would you like me to apply",
    "would you like me to proceed",
    "waiting for confirmation",
    "waiting for your confirmation",
    "awaiting confirmation",
    "awaiting your confirmation",
    "pending confirmation",
    "pending your confirmation",
    "once you confirm",
    "ready to apply",
    "i can implement",
    "i can proceed",
    "i'll apply",
    "i will apply",
    "i'll proceed",
    "i will proceed",
    "i'll implement",
    "i will implement",
    "i'll make the changes",
    "i will make the changes",
    "i'll go ahead",
    "i will go ahead",
    "i'm ready to apply",
    "i am ready to apply",
];

/// Frases con las que el modelo afirma haber aplicado cambios.
const FRASES_EDICION: &[&str] = &[
    "he aplicado",
    "he editado",
    "he modificado",
    "he creado",
    "he actualizado",
    "he cambiado",
    "he corregido",
    "he anadido",
    "he agregado",
    "he implementado",
    "he arreglado",
    "he renombrado",
    "he eliminado",
    "he borrado",
    "cambios aplicados",
    "cambios realizados",
    "cambios hechos",
    "ya aplique",
    "ya edite",
    "ya modifique",
    "ya actualice",
    "ya cree",
    "i've applied",
    "i have applied",
    "i've updated",
    "i have updated",
    "i've edited",
    "i have edited",
    "i've modified",
    "i have modified",
    "i've created",
    "i have created",
    "i've changed",
    "i have changed",
    "i've fixed",
    "i have fixed",
    "i've added",
    "i have added",
    "i've implemented",
    "i have implemented",
    "changes applied",
    "changes made",
    "edits applied",
];

/// Verbos (en infinitivo o imperativo) con los que el usuario pide un
/// cambio. Se comparan como palabra completa tras normalizar.
const VERBOS_EDICION: &[&str] = &[
    "anade",
    "anadir",
    "agrega",
    "agregar",
    "implementa",
    "implementar",
    "corrige",
    "corregir",
    "arregla",
    "arreglar",
    "cambia",
    "cambiar",
    "modifica",
    "modificar",
    "edita",
    "editar",
    "crea",
    "crear",
    "escribe",
    "escribir",
    "refactoriza",
    "refactorizar",
    "actualiza",
    "actualizar",
    "elimina",
    "eliminar",
    "borra",
    "borrar",
    "renombra",
    "renombrar",
    "mueve",
    "mover",
    "reemplaza",
    "reemplazar",
    "sustituye",
    "sustituir",
    "ajusta",
    "ajustar",
    "mejora",
    "mejorar",
    "optimiza",
    "optimizar",
    "fix",
    "add",
    "implement",
    "update",
    "change",
    "create",
    "write",
    "edit",
    "modify",
    "remove",
    "delete",
    "rename",
    "move",
    "replace",
    "refactor",
    "correct",
    "patch",
];

/// ¿El texto final del asistente aplaza el trabajo o lo deja pendiente?
#[must_use]
pub fn texto_aplaza_trabajo(texto: &str) -> bool {
    let t = normalizar_sin_acentos(texto);
    FRASES_APLAZO.iter().any(|frase| t.contains(frase))
}

/// ¿El texto final del asistente afirma haber aplicado cambios?
#[must_use]
pub fn texto_afirma_edicion(texto: &str) -> bool {
    let t = normalizar_sin_acentos(texto);
    FRASES_EDICION.iter().any(|frase| t.contains(frase))
}

/// ¿La petición del usuario pide un cambio (imperativo o infinitivo de
/// edición)? Evita disparar la guarda en preguntas o análisis.
#[must_use]
pub fn peticion_pide_edicion(texto: &str) -> bool {
    let t = normalizar_sin_acentos(texto);
    t.split(|c: char| !c.is_alphanumeric())
        .any(|palabra| VERBOS_EDICION.contains(&palabra))
}

/// Aviso de sistema cuando el modelo cerró aplazando el trabajo sin editar.
#[must_use]
pub fn aviso_sin_edicion() -> &'static str {
    "Terminaste el turno sin aplicar cambios y tu mensaje deja el trabajo para \
     después. Si la petición del usuario requiere editar archivos, aplícalos ahora \
     con las herramientas (file_write/file_patch) y verifica el resultado; si no \
     hace falta editar nada, dilo explícitamente y explica por qué."
}

/// Aviso de sistema cuando el modelo afirma haber editado sin editar.
#[must_use]
pub fn aviso_edicion_no_aplicada() -> &'static str {
    "Tu mensaje dice que aplicaste cambios, pero en este turno no ejecutaste \
     ninguna herramienta de edición. Aplica los cambios reales con file_write o \
     file_patch (o corrige tu mensaje si no hacía falta editar)."
}

/// [V44] Decide si el turno debe reintentarse porque el modelo cerró sin
/// editar cuando la petición pedía cambios. Devuelve el aviso de sistema a
/// inyectar (uno solo por turno). `permite_edicion` es falso en modo plan o
/// meta (ahí no se espera que el modelo edite). Pura y determinista.
#[must_use]
pub fn decidir_reintento_sin_edicion(
    guardas: &GuardasTurno,
    ya_reintentado: bool,
    hubo_edicion: bool,
    permite_edicion: bool,
    texto_final: &str,
    peticion_usuario: &str,
) -> Option<&'static str> {
    if !guardas.habilitadas
        || !guardas.reintento_sin_edicion
        || ya_reintentado
        || hubo_edicion
        || !permite_edicion
    {
        return None;
    }
    if !peticion_pide_edicion(peticion_usuario) {
        return None;
    }
    if texto_afirma_edicion(texto_final) {
        return Some(aviso_edicion_no_aplicada());
    }
    if texto_aplaza_trabajo(texto_final) {
        return Some(aviso_sin_edicion());
    }
    None
}

/// [V56] Aviso de sistema para la revisión final (opt-in `--revision`): tras
/// editar y antes de cerrar, el modelo repasa el enunciado y los casos límite.
#[must_use]
pub fn aviso_revision_final() -> &'static str {
    "Antes de cerrar: revisa el enunciado y la documentación del proyecto y \
     comprueba los casos límite (entradas vacías, tipos, excepciones y valores \
     por defecto). Ejecuta las pruebas visibles y corrige lo que falte; si ya \
     está todo, responde confirmando qué verificaste."
}

/// [V56] Decide si el turno debe hacer una pasada de revisión final (opt-in
/// `guardas.revision_final`): el modelo editó, la petición pedía cambios y ya
/// dio su respuesta final. Un solo reintento por turno. Pura y determinista.
#[must_use]
pub fn decidir_revision_final(
    guardas: &GuardasTurno,
    ya_revisado: bool,
    hubo_edicion: bool,
    permite_edicion: bool,
    texto_final: &str,
    peticion_usuario: &str,
) -> Option<&'static str> {
    if !guardas.habilitadas
        || !guardas.revision_final
        || ya_revisado
        || !hubo_edicion
        || !permite_edicion
        || texto_vacio(texto_final)
    {
        return None;
    }
    if !peticion_pide_edicion(peticion_usuario) {
        return None;
    }
    Some(aviso_revision_final())
}
