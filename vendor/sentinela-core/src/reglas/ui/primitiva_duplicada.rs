/*! `ui-primitiva-duplicada`: dos archivos envolviendo la misma primitiva en paralelo.

[por que dueño único] Con dos envoltorios, cada pantalla elige el suyo y las primitivas divergen
(estados, foco, teclado). El segundo dueño es el fallo, aunque su archivo viva en `componentes/`.

[por que la base hermana cuenta como dueña] Si la base ya aporta el componente, el producto tiene
cero dueños locales para esa primitiva: cualquier envoltorio local es duplicado, no alternativa.

[por que sin bypass inline] Igual que `ui-primitiva-cruda`: solo `[[excepcion]]` en
`sentinela.toml` o `[ui]` callan esta regla, con motivo y caducidad visibles en el cierre. */

use crate::hallazgo::Hallazgo;

use super::indice::{ArchivoUi, Primitiva};
use super::Dueno;

/// Todas las primitivas vigiladas, en el orden del catálogo.
pub const TODAS_LAS: &[Primitiva] = &[
    Primitiva::Boton, Primitiva::Dialogo, Primitiva::Selector, Primitiva::Entrada,
    Primitiva::AreaTexto, Primitiva::Casilla, Primitiva::Tabla, Primitiva::Menu,
];

/// Hallazgos de dueño duplicado: un hallazgo por archivo implicado, con la lista completa.
pub fn hallazgos(
    internos: &[ArchivoUi],
    dueno_externo: &std::collections::BTreeMap<Primitiva, Dueno>,
) -> Vec<Hallazgo> {
    let mut salida = Vec::new();
    for primitiva in TODAS_LAS {
        let mut candidatos: Vec<&ArchivoUi> = internos.iter()
            .filter(|a| a.es_dueno_de(*primitiva)).collect();
        candidatos.sort_by(|a, b| a.ruta.cmp(&b.ruta));
        if candidatos.is_empty() { continue; }
        if let Some(externo) = dueno_externo.get(primitiva) {
            for candidato in &candidatos {
                salida.push(Hallazgo::nuevo("ui-primitiva-duplicada", &candidato.ruta,
                    linea_de(candidato, *primitiva),
                    format!(
                        "ya existe <{}> ({}) de {} en la base; este segundo envoltorio no debe existir: deja un único dueño",
                        externo.nombre, externo.ruta, primitiva.nombre()
                    )));
            }
            continue;
        }
        if candidatos.len() < 2 { continue; }
        let lista: Vec<String> = candidatos.iter()
            .map(|c| format!("<{}> ({})", c.exporta, c.ruta)).collect();
        for candidato in &candidatos {
            salida.push(Hallazgo::nuevo("ui-primitiva-duplicada", &candidato.ruta,
                linea_de(candidato, *primitiva),
                format!(
                    "{} tiene {} dueños en paralelo ({}): deja un único componente centralizado",
                    primitiva.nombre(), candidatos.len(), lista.join(", ")
                )));
        }
    }
    salida
}

/// Línea de la primera señal de dueño de la primitiva en el archivo.
fn linea_de(archivo: &ArchivoUi, primitiva: Primitiva) -> usize {
    archivo.dueno_lineas.get(&primitiva).copied().unwrap_or(1)
}