/*! Reglas UI de árbol: primitivas crudas y dueños duplicados, por autodescubrimiento.

[por que de árbol y no por archivo] La regla necesita saber quién es el dueño de cada primitiva
en todo el árbol (y en la base hermana), y el dueño puede no estar tocado. El motor acumula los
hechos por archivo en paralelo y aquí se resuelven una vez por pasada, filtrando a lo tocado.

[por que cero configuración] Los nombres de componente prohibidos no viven en Rust: salen del
export del archivo dueño. Un proyecto sin wrapper para una primitiva recibe el aviso de
centralizar igualmente; declararlo en `sentinela.toml` solo sirve para excepciones acotadas. */

pub mod fabricas;
pub mod indice;
pub mod input_numerico_crudo;
pub mod primitiva_nativa;
pub mod primitiva_cruda;
pub mod primitiva_duplicada;

use std::collections::BTreeMap;
use std::path::Path;

use crate::descubrir;
use crate::motor::TAMANO_MAXIMO;
use crate::vista::Vista;

use super::css::proveedores;
use indice::{ArchivoUi, Primitiva};

/// Tope de archivos .tsx/.jsx que se leen de una base hermana en una pasada.
const TOPE_EXTERNOS: usize = 128;

/// Dueño descubierto de una primitiva: nombre exportado y ruta presentable.
#[derive(Debug, Clone)]
pub struct Dueno {
    pub nombre: String,
    pub ruta: String,
}

/// Ajuste opcional de `[ui]` en `sentinela.toml`: rutas excluidas y primitivas omitidas.
#[derive(Debug, Default, Clone)]
pub struct AjusteUi {
    pub excluir: Vec<String>,
    pub omitir: Vec<String>,
}

/// Primer dueño interno de cada primitiva (orden estable por ruta).
pub fn duenos_internos(archivos: &[ArchivoUi]) -> BTreeMap<Primitiva, Dueno> {
    resolver(archivos)
}

/// Dueños que aportan las bases hermanas declaradas en los manifiestos de `raiz`.
///
/// [por que el uso cuenta también en el producto] El Modal genérico apenas se renderiza
/// dentro de su base (lo usan los productos): contando solo la base ganaba Licencia, que sí
/// se monta en el arranque de la propia base. Los usos de `internos` desempatan igual.
pub fn duenos_externos(raiz: &Path, internos: &[ArchivoUi]) -> BTreeMap<Primitiva, Dueno> {
    resolver_con_usos(&externos_de(raiz), internos)
}

/// Archivos UI de las bases hermanas, con ruta de presentación desde el padre común.
///
/// La ruta que cita el mensaje (`plugin-base/interfaz/src/componentes/Boton.tsx`) se compone
/// quitando el padre directo de la raíz: es la misma forma en que la usuaria nombra la carpeta.
pub fn externos_de(raiz: &Path) -> Vec<ArchivoUi> {
    let dirs = proveedores::dirs(raiz);
    if dirs.is_empty() { return Vec::new(); }
    let padre = raiz.canonicalize().ok().and_then(|c| c.parent().map(|p| p.to_path_buf()));
    let mut salida = Vec::new();
    for dir in dirs {
        for archivo in descubrir::descubrir(&dir) {
            if salida.len() >= TOPE_EXTERNOS { return salida; }
            if !es_tsx(&archivo.ruta) || archivo.bytes > TAMANO_MAXIMO { continue; }
            let Ok(texto) = std::fs::read_to_string(&archivo.absoluta) else { continue };
            if crate::motor::es_generado(&texto) { continue; }
            let presentacion = presentable(&archivo.absoluta, padre.as_deref());
            let vista = Vista::nueva(crate::lenguaje::Lenguaje::de(&archivo.absoluta), texto);
            if let Some(hechos) = indice::extraer(&presentacion, &vista) {
                salida.push(hechos);
            }
        }
    }
    salida
}

/// ¿La ruta es .tsx o .jsx? Solo ahí vive la señal cruda de JSX.
pub fn es_tsx(ruta: &str) -> bool {
    ruta.ends_with(".tsx") || ruta.ends_with(".jsx")
}

/// ¿La ruta es `.ts` vanilla (sin JSX), donde los controles nacen de fábricas DOM?
pub fn es_ts_vanilla(ruta: &str) -> bool {
    ruta.ends_with(".ts") && !ruta.ends_with(".d.ts")
}

/// ¿La ruta aporta hechos UI? `.tsx/.jsx` (JSX) o `.ts` (fábricas `createEl`/`createElement`).
pub fn es_fuente_ui(ruta: &str) -> bool {
    es_tsx(ruta) || es_ts_vanilla(ruta)
}

/// Hechos UI de un archivo: JSX en `.tsx/.jsx`, fábricas DOM en `.ts`; `None` si no aplica.
pub fn hechos(ruta: &str, vista: &Vista) -> Option<ArchivoUi> {
    if es_tsx(ruta) { indice::extraer(ruta, vista) } else { fabricas::hechos(ruta, vista) }
}

/// Ruta de presentación de un archivo externo, relativa al padre común si se puede.
fn presentable(absoluta: &Path, padre: Option<&Path>) -> String {
    if let Some(padre) = padre {
        if let (Ok(canonica), Ok(rel)) = (absoluta.canonicalize(), absoluta.strip_prefix(padre)) {
            let _ = canonica;
            return rel.to_string_lossy().replace('\\', "/");
        }
        if let Ok(rel) = absoluta.strip_prefix(padre) {
            return rel.to_string_lossy().replace('\\', "/");
        }
    }
    absoluta.file_name().map_or_else(|| absoluta.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned())
}

/// Mapa primitiva -> primer dueño candidato, en orden de ruta para que dos pasadas coincidan.
/// Mapa primitiva -> mejor dueño candidato.
///
/// [por que ranking y no orden de ruta] El primero alfabético era `BarraVentana` o `Presets`
/// (renderizan botones/entradas anidados), no el componente de la primitiva. Gana el
/// envoltorio fuerte, luego el elemento raíz; desempata envolver menos primitivas y la ruta.
fn resolver(archivos: &[ArchivoUi]) -> BTreeMap<Primitiva, Dueno> {
    resolver_con_usos(archivos, &[])
}

/// Como `resolver`, pero contando usos de etiqueta también en `otros` (el producto consumidor).
fn resolver_con_usos(archivos: &[ArchivoUi], otros: &[ArchivoUi]) -> BTreeMap<Primitiva, Dueno> {
    let mut salida: BTreeMap<Primitiva, Dueno> = BTreeMap::new();
    for primitiva in primitiva_duplicada::TODAS_LAS {
        let mut candidatos: Vec<&ArchivoUi> = archivos.iter()
            .filter(|a| a.es_dueno_de(*primitiva)).collect();
        // El genérico gana al específico: por uso real en el árbol (Boton se renderiza en
        // decenas de archivos; Hueco, en ninguno) y, a igual uso, por menos crudos internos.
        candidatos.sort_by(|a, b| {
            let clave = |x: &ArchivoUi| (
                x.nivel_dueno(*primitiva), x.dueno_lineas.len(),
                std::cmp::Reverse(usos(x, archivos) + usos(x, otros)), x.crudos.len(), x.ruta.clone(),
            );
            clave(a).cmp(&clave(b))
        });
        if let Some(mejor) = candidatos.first() {
            salida.insert(*primitiva, Dueno {
                nombre: mejor.exporta.clone(),
                ruta: mejor.ruta.clone(),
            });
        }
    }
    salida
}

/// ¿Cuántos archivos del conjunto renderizan `<Nombre>`? El dueño genérico se usa por todas partes.
fn usos(candidato: &ArchivoUi, archivos: &[ArchivoUi]) -> usize {
    archivos.iter()
        .filter(|otro| otro.ruta != candidato.ruta && otro.etiquetas.contains(&candidato.exporta))
        .count()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::lenguaje::Lenguaje;

    // Sin expect/unwrap (lint del workspace): el doble vacío hace fallar los asserts de arriba.
    fn archivo(ruta: &str, fuente: &str) -> ArchivoUi {
        match hechos(ruta, &Vista::nueva(Lenguaje::Ts, fuente.to_owned())) {
            Some(a) => a,
            None => ArchivoUi {
                ruta: ruta.to_owned(), exporta: String::new(),
                en_componentes: indice::en_componentes(ruta), crudos: Vec::new(),
                dueno_lineas: BTreeMap::new(), fuertes: BTreeMap::new(), raiz_lineas: BTreeMap::new(), etiquetas: std::collections::BTreeSet::new(),
            },
        }
    }

    /// Un envoltorio local sobre una primitiva que la base ya da es duplicado; el crudo cita la base.
    #[test]
    fn el_dueno_externo_manda_sobre_el_local() {
        let base = vec![archivo("base/interfaz/src/componentes/Boton.tsx",
            "export function Boton() { return <button type=\"button\">ok</button>; }\n")];
        let producto = vec![
            archivo("interfaz/src/componentes/BotonMio.tsx",
                "export function BotonMio() { return <button type=\"button\">ok</button>; }\n"),
            archivo("interfaz/src/Pantalla.tsx",
                "export const Pantalla = () => <button type=\"button\">ok</button>;\n"),
        ];
        let externos = resolver(&base);
        let internos = resolver(&producto);
        let ajuste = AjusteUi::default();
        let crudos = primitiva_cruda::hallazgos(&producto, &externos, &internos, &ajuste);
        assert_eq!(crudos.len(), 1, "{crudos:?}");
        assert!(crudos[0].mensaje.contains("<Boton> (base/interfaz/src/componentes/Boton.tsx)"), "{}", crudos[0].mensaje);
        let duplicados = primitiva_duplicada::hallazgos(&producto, &externos);
        assert_eq!(duplicados.len(), 1, "{duplicados:?}");
        assert!(duplicados[0].mensaje.contains("único dueño"), "{}", duplicados[0].mensaje);
    }

    /// Sin dueño en ningún sitio, el crudo pide centralizar; la excepción [ui] lo calla por ruta.
    #[test]
    fn sin_dueno_pide_centralizar_y_ui_excluye() {
        let producto = vec![archivo("interfaz/src/Pantalla.tsx",
            "export const Pantalla = () => <div role=\"dialog\" aria-modal=\"true\" />;\n")];
        let vacio = BTreeMap::new();
        let ajuste = AjusteUi::default();
        let crudos = primitiva_cruda::hallazgos(&producto, &vacio, &vacio, &ajuste);
        assert_eq!(crudos.len(), 1, "{crudos:?}");
        assert!(crudos[0].mensaje.contains("componente centralizado"), "{}", crudos[0].mensaje);
        let ajuste = AjusteUi { excluir: vec!["interfaz/src/Pantalla.tsx".into()], omitir: vec![] };
        assert!(primitiva_cruda::hallazgos(&producto, &vacio, &vacio, &ajuste).is_empty());
    }

    /// Entre dos raíces de diálogo, cita al genérico (menos crudos internos) y no al específico.
    #[test]
    fn el_dueno_generico_gana_sobre_el_especifico() {
        use super::indice::Primitiva;
        let generico = archivo("componentes/Modal.tsx",
            "export function Modal() { return <div role=\"dialog\" aria-modal=\"true\"><button>x</button></div>; }\n");
        let especifico = archivo("componentes/Licencia.tsx",
            "export function Licencia() {\n return <div role=\"dialog\">\n<button>a</button>\n<button>b</button>\n</div>; }\n");
        let mapa = resolver(&[generico, especifico]);
        assert_eq!(mapa.get(&Primitiva::Dialogo).map(|d| d.nombre.as_str()), Some("Modal"));
    }

    /// A igual nivel, el dueño citado es el que más se usa (Boton sobre Hueco, medido en vivo).
    #[test]
    fn el_dueno_mas_usado_gana() {
        use super::indice::Primitiva;
        let hueco = archivo("componentes/Hueco.tsx",
            "export function Hueco() { return <button type=\"button\">h</button>; }\n");
        let boton = archivo("componentes/Boton.tsx",
            "export function Boton() { return <button type=\"button\">b</button>; }\n");
        let pantalla = archivo("src/Pantalla.tsx",
            "export const Pantalla = () => <div><Boton>x</Boton><Boton>y</Boton></div>;\n");
        let mapa = resolver(&[hueco, boton, pantalla]);
        assert_eq!(mapa.get(&Primitiva::Boton).map(|d| d.nombre.as_str()), Some("Boton"));
    }

    /// SG-222: un control creado con `createEl('input', …)` en un `.ts` fuera de componentes es
    /// `ui-primitiva-cruda` igual que un `<input>` JSX; dentro de `components/ui/` calla (interno).
    #[test]
    fn las_fabricas_dom_en_ts_entran_a_la_regla() {
        let producto = vec![archivo("interfaz/src/features/settings/social-links.ts",
            "export function montar() {\n  const campo = createEl('input', { type: 'url' });\n  return campo;\n}\n")];
        let vacio = BTreeMap::new();
        let ajuste = AjusteUi::default();
        let crudos = primitiva_cruda::hallazgos(&producto, &vacio, &vacio, &ajuste);
        assert_eq!(crudos.len(), 1, "{crudos:?}");
        assert!(crudos[0].mensaje.contains("createEl('input')"), "{}", crudos[0].mensaje);
        assert!(crudos[0].mensaje.contains("componente centralizado"), "{}", crudos[0].mensaje);
        let componente = vec![archivo("interfaz/src/components/ui/input.ts",
            "export function createInput() { return createEl('input', {}); }\n")];
        assert!(primitiva_cruda::hallazgos(&componente, &vacio, &vacio, &ajuste).is_empty());
    }

    /// Dos dueños internos de la misma primitiva: duplicada en ambos archivos.
    #[test]
    fn dos_duenos_internos_son_duplicados() {
        let producto = vec![
            archivo("interfaz/src/componentes/ModalA.tsx",
                "export function ModalA() { return <div role=\"dialog\" />; }\n"),
            archivo("interfaz/src/componentes/ModalB.tsx",
                "export function ModalB() { return <section aria-modal=\"true\" />; }\n"),
        ];
        let duplicados = primitiva_duplicada::hallazgos(&producto, &BTreeMap::new());
        assert_eq!(duplicados.len(), 2, "{duplicados:?}");
        assert!(duplicados.iter().all(|h| h.mensaje.contains("2 dueños")), "{duplicados:?}");
    }
}