/*! Índice global de tokens y clases de un árbol: la base de las reglas CSS.

[por que global] `var(--x)` se define en un archivo y se usa en otro; lo mismo una clase. Un índice
por archivo daría un falso positivo por cada cruce.

[por que se construye por archivo y se funde] El motor ya lee y prepara cada archivo en paralelo.
Un índice por pasada sobre el árbol volvería a leerlo entero y en serie; acumular la parte de cada
archivo y fundirla conserva el paralelismo sin releer nada.

[por que las definiciones runtime] `.style.setProperty('--x', v)` es una definición de token
legítima; el nombre literal se indexa igual que un `--x: v` de CSS. También lo es la clave de un
objeto de React (`style={{ '--corte': x }}`): el atributo es un estilo en línea, pero la clave
declara un token que el CSS consume. Un nombre calculado (`` `--${x}` ``) queda invisible, igual
que en VarSense: el tope documentado, no un olvido.

[por que los portadores] Una clase puede viajar por una constante (`const btn = "btn-primary"`) y
usarse en otro archivo. Sin seguirlas, cada clase pasada así se reportaría huérfana.

[por que el estilo en línea también se indexa] El mismo patrón decide qué es un estilo en línea y
cuál es la excepción `setProperty('--…')`. Tenerlo en un solo sitio evita que dos reglas discrepen.

[por que dos vistas] `con_cadenas` (comentarios en blanco, cadenas intactas) es la que hace falta
para lo que vive dentro de una cadena: `setProperty('--x')`, `className="x"`. `codigo` (además las
cadenas en blanco) es la que hace falta para lo que es código: `style={{` y `.style.x =`. Leer los
marcadores de código de `con_cadenas` hacía que el propio fuente de VarSense —cuyas regex llevan
`style={{` como texto— apareciera con 33 estilos en línea que no existen. Ambas vistas conservan
los saltos de línea, así que una se indexa contra la otra por número de línea.

[por que HTML sí entra, pero aparte] `descubrir` no considera fuente al HTML (abriría todos los
`.html` de un `dist`), pero el motor suma las clases de `.html` estáticos con `descubrir_html`,
que aplica las mismas exclusiones técnicas y de `.sentinelaignore`. */

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::lenguaje::Lenguaje;
use super::consumo::{clases_en_cadena, consumidores, prefijos_de_plantilla, selectores};
use crate::reglas::apoyo;
use crate::vista::Vista;

/// Una definición de token, con su valor literal si lo tiene.
#[derive(Debug, Clone)]
pub struct Definicion {
    pub ruta: String,
    pub linea: usize,
    /// Bloque de reglas donde se declara (`:root`, `.dark`, `@theme inline`…). Dos valores iguales
    /// en ámbitos distintos son el tema claro y el oscuro, no una duplicación.
    pub ambito: String,
    pub valor: Option<String>,
}

/// Un bloque de regla CSS (selector + cuerpo) para las reglas de recetas visuales.
#[derive(Debug, Clone)]
pub struct BloqueCss {
    pub ruta: String,
    pub linea: usize,
    pub selector: String,
    pub cuerpo: String,
}

/// Una clase declarada en CSS, con su archivo y línea.
#[derive(Debug, Clone)]
pub struct ClaseCss {
    pub nombre: String,
    pub ruta: String,
    pub linea: usize,
}

/// Una declaración CSS de propiedad normal (no token), para el valor hardcodeado.
#[derive(Debug, Clone)]
pub struct Valor {
    pub ruta: String,
    pub linea: usize,
    pub propiedad: String,
    pub valor: String,
}

/// Un uso de `var(--x)`, para reportarlo si el token no está declarado.
#[derive(Debug, Clone)]
pub struct UsoVar {
    pub ruta: String,
    pub linea: usize,
    pub token: String,
    /// `var(--x, reserva)`: sin declaración el navegador usa la reserva, no rompe.
    pub con_reserva: bool,
}

/// Un estilo en línea escrito desde código, ya descontada la excepción de `setProperty`.
#[derive(Debug, Clone)]
pub struct Inline {
    pub ruta: String,
    pub linea: usize,
}

#[derive(Debug, Default, Clone)]
pub struct Indice {
    /// Tokens declarados (`--x`) y dónde.
    pub tokens: BTreeMap<String, Vec<Definicion>>,
    /// Clases con su definición.
    pub clases: Vec<ClaseCss>,
    /// Usos de `var(--x)` con su línea.
    pub usos: Vec<UsoVar>,
    /// Declaraciones de propiedad normal, para el valor hardcodeado.
    pub valores: Vec<Valor>,
    /// Bloques de regla CSS (selector y cuerpo) para juzgar recetas de componentes.
    pub bloques: Vec<BloqueCss>,
    /// Estilos en línea desde TS/JS.
    pub inline: Vec<Inline>,
    /// Valores arbitrarios de Tailwind (`bg-[#111]`, `text-[10px]`): la clase lleva el valor
    /// literal dentro, así que escapa a la revisión de declaraciones CSS (SG-54, Fase 0).
    pub arbitrarios: Vec<Valor>,
    /// Nombres que aparecen en un consumidor (atributo, `classList`, portador).
    pub usadas: BTreeSet<String>,
    /// Prefijos de una clase armada con plantilla (`toastAccionBtn${variante}`): la clase completa
    /// no se escribe nunca, así que se compara por prefijo.
    pub prefijos: BTreeSet<String>,
    /// `"<ruta>:<regla>"` → líneas con `sentinela-ok(<regla>):`, la propia y la siguiente.
    suprimidas: BTreeMap<String, BTreeSet<usize>>,
    /// `"<ruta>:<regla>"` declaradas con la marca legacy de archivo en la cabecera.
    suprimidas_archivo: BTreeSet<String>,
}

static DEFINICION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"--([A-Za-z0-9_-]+)\s*:\s*([^;{}]+)")
});
static RUNTIME: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"setProperty\s*\(\s*['"`](--[A-Za-z0-9_-]+)['"`]"#)
});
/// La misma llamada vista en `codigo`, donde el nombre ya está en blanco: solo queda la invocación.
static LLAMADA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"setProperty\s*\(\s*['"`]\s*['"`]"#)
});
/// Clave de un objeto de estilo de React: `'--corte': valor`.
static CLAVE_ESTILO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"['"`](--[A-Za-z0-9_-]+)['"`]\s*:"#)
});
/// Una propiedad de estilo escrita en camelCase: `color`, `paddingTop`, `backgroundColor`.
static PROPIEDAD_ESTILO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"[A-Za-z][A-Za-z0-9]*\s*:")
});
/// Selector de clase dentro de una línea que abre bloque: `.btn {`, `canvas.planoMesa {`.
/// Un selector puede empezar por la etiqueta (`div.caja`) o colgar de un ancestro; la clase se
/// reconoce en cualquier posición, no solo al principio.
static SELECTOR: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\.([A-Za-z_][A-Za-z0-9_-]*)")
});
/// Línea que es una propiedad CSS y no un selector: `color: red;` no define la clase `color`.
static PROPIEDAD: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"^\s*[a-zA-Z-]+\s*:")
});
/// Regla de Tailwind v4 que genera el CSS a partir de una clase: `@utility x-*`, `@custom-variant`.
/// El selector lo escribe el compilador, no el archivo, así que aquí no hay clase definida.
static AT_REGLA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"^\s*@[a-zA-Z-]")
});
static USO_VAR: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"var\(\s*(--[A-Za-z0-9_-]+)"));
/// Atributo `class` de HTML estático.
static CLASE_HTML: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r#"(?i)\bclass\s*=\s*["']([^"']+)["']"#));
/// Una declaración de propiedad dentro de un bloque: `font-size: 14px;`.
static DECLARACION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"([a-zA-Z-]+)\s*:\s*([^;{}]+)")
});
/// Estilo en línea de React: `style={{ … }}`.
static INLINE_JSX: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"style\s*=\s*\{\s*\{"));
/// Estilo sobre un nodo: `el.style.color = …`.
static INLINE_DOM: LazyLock<Option<Regex>> = LazyLock::new(|| apoyo::compilar(r"\.style\s*\.\s*[a-zA-Z][A-Za-z0-9]*\s*="));
/// La única escritura del DOM permitida: declarar un token en tiempo de ejecución.
static SET_PROPERTY: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r#"\.style\s*\.\s*setProperty\s*\(\s*['"`]--[A-Za-z0-9_-]+['"`]"#)
});
/// Clase arbitraria de Tailwind: prefijo de color/tamaño y valor entre corchetes.
static ARBITRARIA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"\b(bg|text|border|fill|stroke|from|to|via|ring|outline|shadow)-\[([^\]]+)\]")
});
static SUPRESION: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"sentinela-ok\(([a-z0-9-]+)\)\s*:|sentinel-disable(?:-next-line)?\s+([a-z0-9-]+)")
});
/// Supresión de archivo completo (sintaxis legacy de Sentinel, marca de archivo + regla).
static SUPRESION_ARCHIVO: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"sentinel-disable-file\s+([a-z0-9-]+)")
});
/// Bloque CSS de primer o segundo nivel: selector y cuerpo sin llaves internas.
static BLOQUE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    apoyo::compilar(r"(?s)([^{}]+)\{([^{}]*)\}")
});

impl Indice {
    /// Suma un archivo ya preparado. Solo CSS y TS/JS aportan algo; el resto se ignora.
    pub fn sumar(&mut self, ruta: &str, vista: &Vista) {
        // La supresión vive en un comentario, que `con_cadenas` tiene en blanco: se busca en el
        // original. El resto de hechos salen de `con_cadenas`, donde un comentario no declara nada.
        self.anotar_supresiones(ruta, &vista.original);
        match vista.lenguaje {
            Lenguaje::Css => self.sumar_css(ruta, &vista.con_cadenas),
            Lenguaje::Ts | Lenguaje::Js => self.sumar_fuente(ruta, &vista.con_cadenas, &vista.codigo),
            _ => {}
        }
    }

    /// Funde la parte de otro archivo, que el motor calcula en paralelo.
    pub fn absorber(&mut self, otro: Self) {
        for (token, definiciones) in otro.tokens {
            self.tokens.entry(token).or_default().extend(definiciones);
        }
        // [por que se ordena] Cada parte viene de un archivo distinto y el paralelismo no garantiza
        // el orden; las reglas de árbol informan la primera aparición y dos pasadas deben coincidir.
        self.clases.extend(otro.clases);
        self.clases.sort_by(|a, b| (&a.ruta, a.linea, &a.nombre).cmp(&(&b.ruta, b.linea, &b.nombre)));
        self.usos.extend(otro.usos);
        self.usos.sort_by(|a, b| (&a.ruta, a.linea, &a.token).cmp(&(&b.ruta, b.linea, &b.token)));
        self.valores.extend(otro.valores);
        self.valores.sort_by(|a, b| (&a.ruta, a.linea, &a.propiedad).cmp(&(&b.ruta, b.linea, &b.propiedad)));
        self.arbitrarios.extend(otro.arbitrarios);
        self.arbitrarios.sort_by(|a, b| (&a.ruta, a.linea, &a.propiedad, &a.valor).cmp(&(&b.ruta, b.linea, &b.propiedad, &b.valor)));
        self.inline.extend(otro.inline);
        self.inline.sort_by(|a, b| (&a.ruta, a.linea).cmp(&(&b.ruta, b.linea)));
        self.bloques.extend(otro.bloques);
        self.bloques.sort_by(|a, b| (&a.ruta, a.linea, &a.selector).cmp(&(&b.ruta, b.linea, &b.selector)));
        self.usadas.extend(otro.usadas);
        self.prefijos.extend(otro.prefijos);
        self.suprimidas_archivo.extend(otro.suprimidas_archivo);
        for (clave, lineas) in otro.suprimidas {
            self.suprimidas.entry(clave).or_default().extend(lineas);
        }
    }

    fn sumar_css(&mut self, ruta: &str, texto: &str) {
        let Some(declaracion) = DECLARACION.as_ref() else { return };
        self.anotar_bloques(ruta, texto);
        // `texto` es `con_cadenas`: los comentarios ya vienen en blanco, así que `/* .btn { */`
        // no define una clase y un `var(--x)` dentro de un comentario no se reporta.
        let mut ambito = String::new();
        for (i, linea) in texto.split('\n').enumerate() {
            let ln = i + 1;
            if let Some(nuevo) = apertura_de_bloque(linea) { ambito = nuevo; }
            self.anotar_token_css(ruta, ln, &ambito, linea);
            self.anotar_clase(ruta, ln, linea);
            self.anotar_uso_var(ruta, ln, linea);
            self.anotar_declaraciones(ruta, ln, linea, declaracion);
        }
    }

    /// Bloques de regla CSS con su selector y cuerpo, para las reglas de recetas visuales.
    fn anotar_bloques(&mut self, ruta: &str, texto: &str) {
        let Some(bloque) = BLOQUE.as_ref() else { return };
        for c in bloque.captures_iter(texto) {
            let (Some(sel), Some(cuerpo)) = (c.get(1), c.get(2)) else { continue };
            let crudo = sel.as_str();
            let recorte = crudo.trim();
            if recorte.is_empty() || recorte.starts_with('@') { continue; }
            let inicio = sel.start() + (crudo.len() - crudo.trim_start().len());
            let linea = texto[..inicio].matches('\n').count() + 1;
            self.bloques.push(BloqueCss {
                ruta: ruta.to_owned(),
                linea,
                selector: recorte.to_owned(),
                cuerpo: cuerpo.as_str().to_owned(),
            });
        }
    }

    /// Clases usadas en HTML estático (`class="a b"`): se suman como consumo del árbol.
    pub fn sumar_html(&mut self, _ruta: &str, texto: &str) {
        let Some(clase) = CLASE_HTML.as_ref() else { return };
        for c in clase.captures_iter(texto) {
            let Some(valor) = c.get(1) else { continue };
            self.usadas.extend(valor.as_str().split_whitespace().map(str::to_owned));
        }
    }

    /// Un `--x: valor` de una línea de CSS, con su valor literal normalizado.
    fn anotar_token_css(&mut self, ruta: &str, ln: usize, ambito: &str, linea: &str) {
        let Some(definicion) = DEFINICION.as_ref() else { return };
        for c in definicion.captures_iter(linea) {
            let (Some(nombre), Some(valor)) = (c.get(1), c.get(2)) else { continue };
            self.tokens.entry(format!("--{}", nombre.as_str())).or_default().push(Definicion {
                ruta: ruta.to_owned(),
                linea: ln,
                ambito: ambito.to_owned(),
                valor: Some(normalizar_valor(valor.as_str())),
            });
        }
    }

    /// Las clases de un selector que abre un bloque en esta línea.
    fn anotar_clase(&mut self, ruta: &str, ln: usize, linea: &str) {
        let Some(selector) = SELECTOR.as_ref() else { return };
        // Solo una línea que abre bloque es un selector. Una propriedad (`margin: 0.5rem`) y una
        // regla de Tailwind (`@utility`) no definen una clase que alguien escriba en `className`.
        if !linea.contains('{') { return; }
        let es_propiedad = PROPIEDAD.as_ref().is_some_and(|r| r.is_match(linea));
        let es_at = AT_REGLA.as_ref().is_some_and(|r| r.is_match(linea));
        if es_propiedad || es_at { return; }
        for c in selector.captures_iter(linea) {
            let Some(nombre) = c.get(1) else { continue };
            self.clases.push(ClaseCss { nombre: nombre.as_str().to_owned(), ruta: ruta.to_owned(), linea: ln });
        }
    }

    /// Un `var(--x)` de la línea, para comprobarlo contra el árbol entero.
    fn anotar_uso_var(&mut self, ruta: &str, ln: usize, linea: &str) {
        let Some(uso_var) = USO_VAR.as_ref() else { return };
        for c in uso_var.captures_iter(linea) {
            let Some(nombre) = c.get(1) else { continue };
            // La reserva empieza justo tras el nombre: una coma antes de cerrar el paréntesis.
            let resto = linea.get(nombre.end()..).unwrap_or("");
            self.usos.push(UsoVar {
                ruta: ruta.to_owned(),
                linea: ln,
                token: nombre.as_str().to_owned(),
                con_reserva: resto.trim_start().starts_with(','),
            });
        }
    }

    /// Clases arbitrarias de Tailwind de la línea (`bg-[#111]`): el valor vive en la clase.
    fn anotar_arbitrarias(&mut self, ruta: &str, ln: usize, linea: &str) {
        let Some(arbitraria) = ARBITRARIA.as_ref() else { return };
        for c in arbitraria.captures_iter(linea) {
            let (Some(prefijo), Some(valor)) = (c.get(1), c.get(2)) else { continue };
            self.arbitrarios.push(Valor {
                ruta: ruta.to_owned(), linea: ln,
                propiedad: prefijo.as_str().to_owned(),
                valor: normalizar_valor(&valor.as_str().replace('_', " ")),
            });
        }
    }

    /// Tokens que el código declara en tiempo de ejecución, solo con nombre literal.
    ///
    /// El nombre va entre comillas, así que se extrae de `texto`; que sea una llamada y no una
    /// cadena que hable de una lo decide `codigo`.
    fn anotar_runtime(&mut self, ruta: &str, ln: usize, texto: &str, codigo: &str) {
        let Some(runtime) = RUNTIME.as_ref() else { return };
        // La llamada se escribe como código; el nombre, entre comillas. Basta con que la vista de
        // código vea la llamada: entonces la mención de `texto` no es una cadena que hable de una.
        let Some(llamada) = LLAMADA.as_ref() else { return };
        if !llamada.is_match(codigo) { return; }
        for nombre in runtime.captures_iter(texto).filter_map(|c| c.get(1)) {
            self.tokens.entry(nombre.as_str().to_owned()).or_default().push(Definicion {
                ruta: ruta.to_owned(),
                linea: ln,
                ambito: String::new(),
                valor: None,
            });
        }
    }

    /// Tokens declarados como clave de un objeto de estilo de React.
    fn anotar_clave_estilo(&mut self, ruta: &str, ln: usize, linea: &str) {
        let Some(clave) = CLAVE_ESTILO.as_ref() else { return };
        for nombre in clave.captures_iter(linea).filter_map(|c| c.get(1)) {
            self.tokens.entry(nombre.as_str().to_owned()).or_default().push(Definicion {
                ruta: ruta.to_owned(),
                linea: ln,
                ambito: String::new(),
                valor: None,
            });
        }
    }

    /// Guarda las declaraciones de la línea que no son un token y tienen valor.
    fn anotar_declaraciones(&mut self, ruta: &str, ln: usize, linea: &str, declaracion: &Regex) {
        let apertura = linea.find('{');
        for c in declaracion.captures_iter(linea) {
            // Un selector con pseudoclase (`.paleta__color:focus-visible {`) también casa con
            // `propiedad: valor`: si el match empieza antes de la llave, no es declaración.
            if apertura.is_some_and(|b| c.get(0).is_some_and(|m| m.start() < b)) { continue; }
            let (Some(propiedad), Some(valor)) = (c.get(1), c.get(2)) else { continue };
            // `--x: v` ya es token; `a:hover {` deja el valor vacío y no es una declaración.
            // `!important` no es parte del valor: `inherit !important` sigue siendo la palabra
            // clave `inherit`, que la regla de valores permite.
            let valor = valor.as_str().split('!').next().unwrap_or("").trim();
            if propiedad.as_str().starts_with('-') || valor.is_empty() { continue; }
            self.valores.push(Valor {
                ruta: ruta.to_owned(),
                linea: ln,
                propiedad: propiedad.as_str().to_ascii_lowercase(),
                valor: normalizar_valor(valor),
            });
        }
    }

    fn sumar_fuente(&mut self, ruta: &str, texto: &str, codigo: &str) {
        // `codigo` decide lo que es código de verdad (`style={{`, `.style.x =`): un `style={{`
        // escrito dentro de una cadena —el fuente de VarSense lo lleva en sus propias regex— no
        // es un estilo escrito. `texto` aporta lo que vive en una cadena (`setProperty('--x')` y
        // los nombres de clase de un `className="…"`).
        let lineas_codigo: Vec<&str> = codigo.split('\n').collect();
        let lineas_texto: Vec<&str> = texto.split('\n').collect();
        for (i, (linea, codigo)) in lineas_texto.iter().zip(&lineas_codigo).enumerate() {
            let ln = i + 1;
            let siguientes = &lineas_texto[i.saturating_add(1)..];
            self.anotar_estilo(ruta, ln, linea, codigo, siguientes);
            self.anotar_arbitrarias(ruta, ln, linea);
        }
        self.sumar_usos_clase(texto);
    }

    /// Suma lo que el CSS de fuera del árbol *declara*: tokens y clases, nada más.
    ///
    /// [por que solo declaraciones] Un consumidor hereda el sistema de diseño de su base: los
    /// tokens viven allí (`--tinta`) y las clases también (`perilla`). Sus usos, sus valores
    /// literales y sus estilos en línea son de aquel árbol y generarían hallazgos sobre él. Con las
    /// declaraciones, el consumidor deja de reportar tokens indefinidos que sí lo están.
    pub fn sumar_declaraciones_css(&mut self, ruta: &str, texto: &str) {
        let mut ambito = String::new();
        for (i, linea) in texto.split('\n').enumerate() {
            let ln = i + 1;
            if let Some(nuevo) = apertura_de_bloque(linea) { ambito = nuevo; }
            self.anotar_token_css(ruta, ln, &ambito, linea);
            self.anotar_clase(ruta, ln, linea);
        }
    }

    /// Suma solo los usos de clase de un texto fuente: nada de tokens, estilos ni supresiones.
    ///
    /// [por que solo usos] El CSS de una base compartida lo consumen proyectos hermanos. De ellos
    /// interesa únicamente qué clases usan: sus tokens y estilos son de su propio árbol y no deben
    /// generar hallazgos sobre la base.
    pub fn sumar_usos_clase(&mut self, texto: &str) {
        self.usadas.extend(consumidores(texto));
        self.usadas.extend(selectores(texto));
        self.usadas.extend(clases_en_cadena(texto));
        self.prefijos.extend(prefijos_de_plantilla(texto));
    }

    /// Anota el token de `setProperty`, la clave de un objeto de estilo y el estilo en línea.
    fn anotar_estilo(&mut self, ruta: &str, ln: usize, linea: &str, codigo: &str, siguientes: &[&str]) {
        self.anotar_runtime(ruta, ln, linea, codigo);
        let prohibido = es_inline_prohibido(codigo, linea, siguientes);
        // La clave `--x` de un objeto de estilo declara un token aunque el estilo esté permitido:
        // es la definición runtime que luego `var(--x)` consume. El objeto suele abrirse en una
        // línea y llevar las claves en las siguientes, así que la región se recorre hasta cerrar.
        if INLINE_JSX.as_ref().is_some_and(|r| r.is_match(codigo)) {
            self.anotar_clave_estilo(ruta, ln, linea);
            let mut profundidad = profundidad_tras_jsx(codigo);
            for (k, sig) in siguientes.iter().take(6).enumerate() {
                if profundidad <= 0 { break; }
                self.anotar_clave_estilo(ruta, ln + k + 1, sig);
                profundidad += profundidad_de(sig);
            }
        }
        if prohibido {
            self.inline.push(Inline { ruta: ruta.to_owned(), linea: ln });
        }
    }

    /// Anota las líneas con una supresión, para que las reglas de árbol también la respeten.
    fn anotar_supresiones(&mut self, ruta: &str, texto: &str) {
        let Some(supresion) = SUPRESION.as_ref() else { return };
        for (i, linea) in texto.split('\n').enumerate() {
            let ln = i + 1;
            self.anotar_supresion_archivo(ruta, linea);
            for c in supresion.captures_iter(linea) {
                let Some(regla) = c.get(1).or_else(|| c.get(2)) else { continue };
                // `apoyo::suprimida` mira la línea y la anterior: se anotan ambas.
                self.suprimidas.entry(format!("{ruta}:{}", regla.as_str())).or_default().extend([ln, ln + 1]);
            }
        }
    }

    /// Anota las supresiones de archivo (`sentinela-disable-file`) que aparezcan en una línea.
    fn anotar_supresion_archivo(&mut self, ruta: &str, linea: &str) {
        let Some(archivo) = SUPRESION_ARCHIVO.as_ref() else { return };
        for c in archivo.captures_iter(linea) {
            if let Some(regla) = c.get(1) {
                self.suprimidas_archivo.insert(format!("{ruta}:{}", regla.as_str()));
            }
        }
    }

    /// ¿Este hallazgo está callado por `sentinela-ok(<regla>): <motivo>`?
    pub fn suprimida(&self, ruta: &str, regla: &str, linea: usize) -> bool {
        let clave = format!("{ruta}:{regla}");
        self.suprimidas_archivo.contains(&clave)
            || self.suprimidas.get(&clave).is_some_and(|l| l.contains(&linea))
    }

    /// ¿Este token está declarado en algún archivo del árbol?
    pub fn declarado(&self, nombre: &str) -> bool {
        self.tokens.contains_key(nombre)
    }

    /// ¿El árbol declara algún token? Sin tokens, el valor hardcodeado no tiene contra qué comparar.
    pub fn hay_tokens(&self) -> bool { !self.tokens.is_empty() }
}

/// Normaliza un valor literal para comparar: sin espacios de más y en minúsculas.
pub fn normalizar_valor(valor: &str) -> String {
    valor.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

/// El ámbito del bloque que abre la línea (`:root {`, `.dark {`, `@theme inline {`), si abre uno.
///
/// [por que basta el último que abre] Un token vive en el bloque más interno que lo envuelve, y
/// los tokens se declaran en bloques de primer nivel. Seguir la llave de cierre para volver al
/// anterior añadiría estado sin cambiar el ámbito de ningún token real.
fn apertura_de_bloque(linea: &str) -> Option<String> {
    let t = linea.trim();
    let (cabecera, _) = t.split_once('{')?;
    let cabecera = cabecera.trim();
    // Un `{` dentro de una declaración (`--x: { }`) no abre un ámbito de tokens.
    if cabecera.is_empty() || cabecera.contains(':') { return None; }
    Some(cabecera.to_owned())
}

/// ¿La línea escribe un estilo en línea que no es la excepción de `setProperty('--…')`?
///
/// `codigo` decide si hay un estilo escrito; `texto` decide si la escritura es el token de
/// `setProperty`, cuyo nombre vive entre comillas y `codigo` tiene en blanco.
/// ¿La línea escribe un estilo en línea que no es declarar tokens?
///
/// `codigo` decide si hay un estilo escrito; `texto` decide si la escritura es el token de
/// `setProperty`, cuyo nombre vive entre comillas y `codigo` tiene en blanco. `siguientes` son las
/// líneas de código que vienen después: un `style={{` cierra en otra línea tan a menudo como en
/// la misma, y la declaración de tokens hay que leerla donde está.
fn es_inline_prohibido(codigo: &str, texto: &str, siguientes: &[&str]) -> bool {
    let jsx = INLINE_JSX.as_ref().is_some_and(|r| r.is_match(codigo));
    let dom = INLINE_DOM.as_ref().is_some_and(|r| r.is_match(codigo));
    if !jsx && !dom { return false; }
    // `setProperty('--x', v)` es la vía declarativa de un token: se permite.
    if SET_PROPERTY.as_ref().is_some_and(|r| r.is_match(texto)) { return false; }
    // Un estilo que solo declara tokens no esquiva el sistema: lo alimenta. `style={{ '--alt': h }}`
    // es la forma normal de pasarle medidas a un componente. Las claves `--x` viven en cadenas, así
    // que la declaración se lee del texto con cadenas, no de `codigo` (donde están en blanco).
    let mut declaracion = codigo_tras_jsx(texto).to_owned();
    if jsx {
        // Solo siguen las líneas mientras el objeto de estilo esté abierto: si cierra en esta
        // línea, lo de abajo es otro elemento y sus propiedades no son de este estilo.
        let mut profundidad = profundidad_tras_jsx(codigo);
        for linea in siguientes.iter().take(6) {
            if profundidad <= 0 { break; }
            declaracion.push('\n');
            declaracion.push_str(linea);
            profundidad += profundidad_de(linea);
        }
    }
    // Declarar solo tokens está permitido; cualquier propiedad normal es el estilo en línea.
    !(jsx && solo_tokens(&declaracion))
}

/// Profundidad de llaves abiertas al final de la línea, contada desde el `style`.
fn profundidad_tras_jsx(codigo: &str) -> isize {
    let desde = codigo.find("style").unwrap_or(0);
    codigo.get(desde..).map(profundidad_de).unwrap_or(0)
}

fn profundidad_de(linea: &str) -> isize {
    let mut d = 0isize;
    for c in linea.chars() {
        match c { '{' => d += 1, '}' => d -= 1, _ => {} }
    }
    d
}

/// El texto que sigue a `style` en la línea: las propiedades declaradas, no el atributo.
fn codigo_tras_jsx(codigo: &str) -> &str {
    match codigo.find("style") {
        Some(i) => codigo.get(i..).unwrap_or(""),
        None => codigo,
    }
}

/// ¿Lo declarado son solo tokens: alguna clave `--x` y ninguna propiedad normal?
fn solo_tokens(declaracion: &str) -> bool {
    let Some(clave) = CLAVE_ESTILO.as_ref() else { return false };
    if !clave.is_match(declaracion) { return false; }
    let sin_tokens = clave.replace_all(declaracion, "");
    !PROPIEDAD_ESTILO.as_ref().is_some_and(|r| r.is_match(&sin_tokens))
}

#[cfg(test)]
#[path = "indice_tests.rs"]
mod pruebas;
