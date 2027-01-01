/**
 * [V97] Diff unificado de la tarjeta de tool (24CA-1 C1): clasifica cada
 * línea en alta, baja, metadato (`@@`, `+++`, `---`) o contexto y resume el
 * conteo `+A −R` para la cabecera.
 */

export type ClaseDiff = "add" | "del" | "meta" | "contexto";

export interface LineaDiff {
  clase: ClaseDiff;
  texto: string;
}

/** Clase visual de una línea de diff unificado. */
export function claseDeLineaDiff(linea: string): ClaseDiff {
  if (/^(\+\+\+|---|@@|diff |index )/.test(linea)) return "meta";
  if (linea.startsWith("+")) return "add";
  if (linea.startsWith("-")) return "del";
  return "contexto";
}

/** Líneas clasificadas del diff (sin la línea vacía final del volcado). */
export function lineasDiff(diff: string): LineaDiff[] {
  const lineas = diff.replace(/\r\n?/g, "\n").split("\n");
  if (lineas.length > 1 && lineas[lineas.length - 1] === "") lineas.pop();
  return lineas.map((texto) => ({ clase: claseDeLineaDiff(texto), texto }));
}

/** Conteo compacto `+A −R` de altas y bajas del diff. */
export function resumenDiff(diff: string): string {
  let altas = 0;
  let bajas = 0;
  for (const linea of lineasDiff(diff)) {
    if (linea.clase === "add") altas += 1;
    else if (linea.clase === "del") bajas += 1;
  }
  return `+${altas} −${bajas}`;
}
