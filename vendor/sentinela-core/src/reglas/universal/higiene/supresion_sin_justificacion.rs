/*! `supresion-sin-justificacion`: callar un aviso sin decir por qué.

[por que mira el texto original] Las supresiones viven en comentarios, y `vista.codigo` los tiene en
blanco: una regla que mirara solo el código no vería nunca el `eslint-disable`.

[por que exige 15 caracteres] «ok», «x» o «temporal» no son un motivo: son un silencio con forma de
comentario. El número es el mismo que usa `sentinela.toml` para sus excepciones.

[por que distingue zona] El texto de la marca aparece también en una cadena que la formatea, en su
documentación y en un bloque de comentario: sin mirar la zona, la regla se dispara contra sí misma. */

use crate::hallazgo::Hallazgo;
use crate::regla::{Familia, Regla};
use crate::reglas::apoyo::{self, Zona};
use crate::vista::Vista;

/// Motivo mínimo de una supresión en línea.
pub const MOTIVO_MINIMO: usize = 15;

/// Marcas que solo valen si están dentro de un comentario.
const EN_COMENTARIO: &[&str] = &[
    "@ts-ignore", "@ts-nocheck", "@ts-expect-error", "eslint-disable", "sentinela-ok(",
];

pub struct SupresionSinJustificacion;

impl Regla for SupresionSinJustificacion {
    fn nombre(&self) -> &'static str { "supresion-sin-justificacion" }
    fn familia(&self) -> Familia { Familia::Universal }
    fn descripcion(&self) -> &'static str { "Supresión de avisos sin motivo, o con un motivo de menos de 15 caracteres" }

    fn analizar(&self, ruta: &str, vista: &Vista) -> Vec<Hallazgo> {
        let lineas: Vec<&str> = vista.original.split('\n').collect();
        let mut salida = Vec::new();
        for (i, linea) in lineas.iter().enumerate() {
            // La línea que define el patrón de una regla no es una supresión.
            if apoyo::es_definicion_de_patron(linea) { continue; }
            if !sin_motivo(linea, &lineas, i, vista) { continue; }
            salida.push(Hallazgo::nuevo(self.nombre(), ruta, i + 1,
                "supresión sin motivo: escribe por qué es seguro, en 15 caracteres o más"));
        }
        salida
    }
}

/// ¿Hay una marca de supresión real (en código o en comentario) sin motivo suficiente?
fn sin_motivo(linea: &str, lineas: &[&str], i: usize, vista: &Vista) -> bool {
    let base = vista.inicio_lineas.get(i).copied().unwrap_or(0);
    // SG-122: el atributo interno `#![allow(` tambien es una supresion y necesita motivo.
    if let Some(pos) = linea.find("#![allow(") {
        if apoyo::zona(vista, base + pos) == Zona::Codigo { return !justificada(linea, lineas, i); }
    }
    if let Some(pos) = linea.find("#[allow(") {
        if apoyo::zona(vista, base + pos) == Zona::Codigo { return !justificada(linea, lineas, i); }
    }
    EN_COMENTARIO.iter().any(|marca| match linea.find(marca) {
        // En prosa de comentario de bloque (`/* … */`) no hay `//` que separe el motivo: la línea
        // entera es el motivo, y basta con que tenga texto suficiente.
        Some(pos) => apoyo::zona(vista, base + pos) == Zona::Comentario
            && !justificada(linea, lineas, i) && !prosa_larga(linea),
        None => false,
    })
}

/// Texto de un comentario de bloque sin `//` propio, con más de un motivo mínimo.
fn prosa_larga(linea: &str) -> bool {
    !linea.contains("//") && linea.trim().chars().count() >= MOTIVO_MINIMO
}

/// ¿La línea, o un comentario justo encima, trae motivo suficiente?
///
/// [por que hasta tres líneas] El motivo de un `#[allow]` suele ir en un comentario de bloque de
/// dos o tres líneas (`/* … * … */`); mirar solo la anterior dejaba fuera esos casos y reportaba
/// supresiones que ya estaban explicadas.
fn justificada(linea: &str, lineas: &[&str], i: usize) -> bool {
    if motivo_en(linea).unwrap_or(false) { return true; }
    for atras in 1..=3usize {
        let Some(anterior) = i.checked_sub(atras).and_then(|p| lineas.get(p)) else { break };
        let recortada = anterior.trim_start();
        let es_comentario = recortada.starts_with("//")
            || recortada.starts_with('*')
            || recortada.starts_with("/*");
        if !es_comentario { break; }
        let texto = recortada.trim_start_matches(['/', '*', ' ', '!']);
        if texto.chars().count() >= MOTIVO_MINIMO { return true; }
    }
    false
}

/// `true` si el comentario de la línea tiene 15 caracteres útiles o más.
fn motivo_en(linea: &str) -> Option<bool> {
    let (_, comentario) = linea.split_once("//")?;
    let texto = comentario.trim().trim_start_matches(['!', '/', ' ']);
    Some(texto.chars().count() >= MOTIVO_MINIMO)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn hallazgos(lenguaje: crate::lenguaje::Lenguaje, texto: &str) -> usize {
        SupresionSinJustificacion.analizar("a", &Vista::nueva(lenguaje, texto.to_owned())).len()
    }

    #[test]
    fn el_skip_sin_motivo_dispara_y_con_motivo_calla() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "// @ts-ignore\nconst a = 1;\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "// @ts-ignore porque el SDK no tiene tipos\nconst a = 1;\n"), 0);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Ts, "// @ts-ignore: ok\nconst a = 1;\n"), 1, "un motivo de 2 letras no vale");
    }

    #[test]
    fn el_allow_en_codigo_sin_comentario_dispara() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#[allow(dead_code)]\nfn a() {}\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust,
            "// lo usa el script de migración, se quita en S9\n#[allow(dead_code)]\nfn a() {}\n"), 0);
    }

    /// Caso real de `MN-Inmobiliaria/src/models/solicitud.rs:180`: el motivo va en un bloque de
    /// dos líneas encima del `#[allow]`.
    #[test]
    fn el_motivo_en_un_bloque_encima_cuenta() {
        let texto = concat!(
            "/* El derive `custom` de validator 0.18 pasa `&Vec` tal cual: la firma con\n",
            " * slice dispara E0308, asi que se permite `ptr_arg` solo aqui. */\n",
            "#[allow(clippy::ptr_arg)]\n",
            "fn validar(fotos: &Vec<String>) {}\n",
        );
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, texto), 0);
        // Sin motivo, sigue disparando.
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust,
            "#[allow(clippy::ptr_arg)]\nfn validar(fotos: &Vec<String>) {}\n"), 1);
    }

    #[test]
    fn sg122_allow_interno_sin_motivo_dispara() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust, "#![allow(dead_code)]\nfn a() {}\n"), 1);
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust,
            "// en este crate de fixtures el codigo muerto es el ejemplo\n#![allow(dead_code)]\nfn a() {}\n"), 0);
    }

    #[test]
    fn el_texto_en_una_cadena_no_es_una_supresion() {
        assert_eq!(hallazgos(crate::lenguaje::Lenguaje::Rust,
            "let e = format!(\"sentinela-ok({regla})\");\n"), 0);
    }
}
