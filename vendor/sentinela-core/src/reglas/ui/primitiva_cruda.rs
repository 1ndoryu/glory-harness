/*! `ui-primitiva-cruda`: control HTML nativo fuera del componente que lo centraliza.

[por que siempre, haya dueño o no] Si la primitiva ya tiene dueño descubierto, el mensaje cita
el componente y la ruta reales y el crudo sobra. Si aún no existe, repetir HTML nativo es lo que
crea el segundo sistema en silencio: el mensaje pide centralizarla en `ui/` o `componentes/`.

[por que sin bypass inline] El comentario `sentinela-ok(...)` no calla esta regla: vive en la
misma línea que se quiere revisar y no deja rastro en el cierre. La vía es `[[excepcion]]` en
`sentinela.toml` (ruta, motivo, dueño y caducidad) o la sección `[ui]` del mismo archivo. */

use crate::hallazgo::Hallazgo;

use super::indice::{ArchivoUi, Primitiva};
use super::{AjusteUi, Dueno};

/// Hallazgos de uso crudo en los archivos internos, resueltos contra dueño externo o interno.
pub fn hallazgos(
    internos: &[ArchivoUi],
    dueno_externo: &std::collections::BTreeMap<Primitiva, Dueno>,
    dueno_interno: &std::collections::BTreeMap<Primitiva, Dueno>,
    ajuste: &AjusteUi,
) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    for archivo in internos {
        for uso in &archivo.crudos {
            // El propio dueño no se acusa de usar su primitiva: renderizarla ES su trabajo.
            if archivo.es_dueno_de(uso.primitiva) { continue; }
            // Interno de un compuesto en carpeta de componentes (el botón de cierre del Modal):
            // no es la primitiva del sistema, es detalle interno. Medido en el taller (SG-54):
            // sin esta exención, todo compuesto de la base salía como uso crudo.
            let interno = archivo.en_componentes
                && archivo.crudos.iter().any(|u| u.primitiva == uso.primitiva);
            if interno { continue; }
            if ajuste.omitir.contains(&uso.primitiva.nombre().to_owned()) { continue; }
            if ajuste.excluir.iter().any(|p| crate::excepciones::coincide(p, &archivo.ruta)) { continue; }
            let mensaje = match dueno_externo.get(&uso.primitiva).or_else(|| dueno_interno.get(&uso.primitiva)) {
                Some(dueno) => format!(
                    "usa <{}> ({}) en vez de {} crudo",
                    dueno.nombre, dueno.ruta, uso.senal
                ),
                None => format!(
                    "{} crudo fuera de componentes base: crea un componente centralizado en ui/ o componentes/ para {} en vez de repetir HTML nativo",
                    uso.senal, uso.primitiva.nombre()
                ),
            };
            salida.push(Hallazgo::nuevo("ui-primitiva-cruda", &archivo.ruta, uso.linea, mensaje));
        }
    }
    salida
}