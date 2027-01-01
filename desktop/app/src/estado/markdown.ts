/**
 * [V97] Subconjunto de Markdown que pinta la app (24CA-1 C1): párrafos,
 * títulos, listas, citas, separadores, tablas, código cercado y en línea,
 * énfasis y enlaces http(s). Sin HTML crudo: el render construye nodos de
 * texto, así que el contenido del modelo nunca se interpreta como HTML.
 */

export type Alineacion = "izq" | "centro" | "der";

export type BloqueMd =
  | { tipo: "parrafo"; texto: string }
  | { tipo: "titulo"; nivel: number; texto: string }
  | { tipo: "codigo"; lenguaje: string; codigo: string }
  | { tipo: "tabla"; cabecera: string[]; alineacion: Alineacion[]; filas: string[][] }
  | { tipo: "lista"; ordenada: boolean; items: string[] }
  | { tipo: "cita"; texto: string }
  | { tipo: "separador" };

export type FragmentoMd =
  | { tipo: "texto"; texto: string }
  | { tipo: "fuerte"; texto: string }
  | { tipo: "cursiva"; texto: string }
  | { tipo: "codigo"; texto: string }
  | { tipo: "enlace"; texto: string; url: string };

const RE_CERCA = /^\s*(`{3,}|~{3,})\s*([\w+-]*)\s*$/;
const RE_TITULO = /^\s*(#{1,6})\s+(.*)$/;
const RE_SEPARADOR = /^\s*(-{3,}|\*{3,}|_{3,})\s*$/;
const RE_CITA = /^\s*>\s?(.*)$/;
const RE_ITEM = /^\s*([-*+]|\d+[.)])\s+(.*)$/;
const RE_SEP_TABLA = /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)+\|?\s*$/;

interface Toma {
  bloque: BloqueMd;
  siguiente: number;
}

function esCerca(linea: string): boolean {
  return RE_CERCA.test(linea);
}

function celdas(linea: string): string[] {
  const limpia = linea.trim().replace(/^\|/, "").replace(/\|$/, "");
  return limpia.split("|").map((c) => c.trim());
}

function esTabla(lineas: string[], i: number): boolean {
  const a = lineas[i] ?? "";
  const b = lineas[i + 1] ?? "";
  return a.includes("|") && RE_SEP_TABLA.test(b);
}

function alineacionDe(celda: string): Alineacion {
  const c = celda.trim();
  if (c.startsWith(":") && c.endsWith(":")) return "centro";
  if (c.endsWith(":")) return "der";
  return "izq";
}

function tomarTabla(lineas: string[], i: number): Toma {
  const cabecera = celdas(lineas[i] ?? "");
  const alineacion = celdas(lineas[i + 1] ?? "").map(alineacionDe);
  const filas: string[][] = [];
  let j = i + 2;
  while (j < lineas.length && (lineas[j] ?? "").trim() !== "" && (lineas[j] ?? "").includes("|")) {
    filas.push(celdas(lineas[j] ?? ""));
    j += 1;
  }
  return { bloque: { tipo: "tabla", cabecera, alineacion, filas }, siguiente: j };
}

function tomarCerca(lineas: string[], i: number): Toma {
  const m = RE_CERCA.exec(lineas[i] ?? "");
  const lenguaje = (m?.[2] ?? "").toLowerCase();
  const marca = m?.[1] ?? "```";
  const cuerpo: string[] = [];
  let j = i + 1;
  while (j < lineas.length && !(lineas[j] ?? "").trim().startsWith(marca)) {
    cuerpo.push(lineas[j] ?? "");
    j += 1;
  }
  return { bloque: { tipo: "codigo", lenguaje, codigo: cuerpo.join("\n") }, siguiente: j + 1 };
}

function tomarLista(lineas: string[], i: number): Toma {
  const items: string[] = [];
  let ordenada = false;
  let j = i;
  while (j < lineas.length) {
    const m = RE_ITEM.exec(lineas[j] ?? "");
    if (m !== null) {
      if (items.length === 0) ordenada = /\d/.test(m[1] ?? "");
      items.push((m[2] ?? "").trim());
      j += 1;
      continue;
    }
    const continua = lineas[j] ?? "";
    if (items.length > 0 && /^\s{2,}\S/.test(continua)) {
      items[items.length - 1] = `${items[items.length - 1] ?? ""} ${continua.trim()}`;
      j += 1;
      continue;
    }
    break;
  }
  return { bloque: { tipo: "lista", ordenada, items }, siguiente: j };
}

function tomarCita(lineas: string[], i: number): Toma {
  const partes: string[] = [];
  let j = i;
  while (j < lineas.length) {
    const m = RE_CITA.exec(lineas[j] ?? "");
    if (m === null) break;
    partes.push(m[1] ?? "");
    j += 1;
  }
  return { bloque: { tipo: "cita", texto: partes.join("\n") }, siguiente: j };
}

function iniciaBloque(lineas: string[], i: number): boolean {
  const l = lineas[i] ?? "";
  return (
    esCerca(l) ||
    RE_TITULO.test(l) ||
    RE_SEPARADOR.test(l) ||
    RE_CITA.test(l) ||
    RE_ITEM.test(l) ||
    esTabla(lineas, i)
  );
}

function tomarParrafo(lineas: string[], i: number): Toma {
  const partes: string[] = [];
  let j = i;
  while (j < lineas.length) {
    const l = lineas[j] ?? "";
    if (l.trim() === "" || (j > i && iniciaBloque(lineas, j))) break;
    partes.push(l);
    j += 1;
  }
  return { bloque: { tipo: "parrafo", texto: partes.join("\n").trim() }, siguiente: j };
}

function tomarTitulo(linea: string): BloqueMd | null {
  const m = RE_TITULO.exec(linea);
  if (m === null) return null;
  return { tipo: "titulo", nivel: (m[1] ?? "#").length, texto: (m[2] ?? "").trim() };
}

/** Toma el bloque que empieza en `i` según su primera línea. */
function tomarBloque(lineas: string[], i: number): Toma {
  const linea = lineas[i] ?? "";
  if (esCerca(linea)) return tomarCerca(lineas, i);
  const titulo = tomarTitulo(linea);
  if (titulo !== null) return { bloque: titulo, siguiente: i + 1 };
  if (RE_SEPARADOR.test(linea)) return { bloque: { tipo: "separador" }, siguiente: i + 1 };
  if (RE_CITA.test(linea)) return tomarCita(lineas, i);
  if (esTabla(lineas, i)) return tomarTabla(lineas, i);
  if (RE_ITEM.test(linea)) return tomarLista(lineas, i);
  return tomarParrafo(lineas, i);
}

/** Divide un texto Markdown en bloques (tolerante a cercas sin cerrar). */
export function parsearMarkdown(texto: string): BloqueMd[] {
  const lineas = texto.replace(/\r\n?/g, "\n").split("\n");
  const bloques: BloqueMd[] = [];
  let i = 0;
  while (i < lineas.length) {
    if ((lineas[i] ?? "").trim() === "") {
      i += 1;
      continue;
    }
    const r = tomarBloque(lineas, i);
    bloques.push(r.bloque);
    i = r.siguiente;
  }
  return bloques;
}

function esEsquemaSeguro(url: string): boolean {
  return /^https?:\/\//i.test(url.trim());
}

interface TomaEnLinea {
  fragmento: FragmentoMd;
  siguiente: number;
}

function leerEnlace(texto: string, i: number): TomaEnLinea | null {
  const cierre = texto.indexOf("]", i + 1);
  if (cierre < 0 || texto[cierre + 1] !== "(") return null;
  const finUrl = texto.indexOf(")", cierre + 2);
  if (finUrl < 0) return null;
  const etiqueta = texto.slice(i + 1, cierre);
  const url = texto.slice(cierre + 2, finUrl).trim();
  if (etiqueta.length === 0 || !esEsquemaSeguro(url)) return null;
  return { fragmento: { tipo: "enlace", texto: etiqueta, url }, siguiente: finUrl + 1 };
}

function leerEnfasis(texto: string, i: number, marca: string): TomaEnLinea | null {
  const desde = i + marca.length;
  const primero = texto[desde] ?? "";
  if (primero === "" || /\s/.test(primero)) return null;
  if (marca.startsWith("_") && i > 0 && /\w/.test(texto[i - 1] ?? "")) return null;
  const fin = texto.indexOf(marca, desde);
  if (fin <= desde) return null;
  if (marca.startsWith("_") && /\w/.test(texto[fin + marca.length] ?? "")) return null;
  const contenido = texto.slice(desde, fin);
  if (marca.length === 1 && contenido.includes("\n")) return null;
  const tipo = marca.length === 2 ? "fuerte" : "cursiva";
  return { fragmento: { tipo, texto: contenido }, siguiente: fin + marca.length };
}

/** Fragmentos en línea: código, enlaces http(s), fuerte y cursiva. */
export function enLinea(texto: string): FragmentoMd[] {
  const salida: FragmentoMd[] = [];
  let plano = "";
  let i = 0;
  const volcar = (): void => {
    if (plano.length > 0) {
      salida.push({ tipo: "texto", texto: plano });
      plano = "";
    }
  };
  while (i < texto.length) {
    const c = texto[i] ?? "";
    const doble = texto[i + 1] === c ? c + c : "";
    if (c === "`") {
      const fin = texto.indexOf("`", i + 1);
      if (fin > i + 1) {
        volcar();
        salida.push({ tipo: "codigo", texto: texto.slice(i + 1, fin) });
        i = fin + 1;
        continue;
      }
    }
    if (c === "[") {
      const enlace = leerEnlace(texto, i);
      if (enlace !== null) {
        volcar();
        salida.push(enlace.fragmento);
        i = enlace.siguiente;
        continue;
      }
    }
    if (c === "*" || c === "_") {
      const enfasis = leerEnfasis(texto, i, doble.length > 0 ? doble : c);
      if (enfasis !== null) {
        volcar();
        salida.push(enfasis.fragmento);
        i = enfasis.siguiente;
        continue;
      }
    }
    plano += c;
    i += 1;
  }
  volcar();
  return salida;
}
