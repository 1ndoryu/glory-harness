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

function rutaDeSeccion(seccion: string): string | null {
  const lineas = seccion.split("\n");
  const mas = lineas.find((l) => l.startsWith("+++ "));
  if (mas !== undefined) {
    const ruta = (mas.slice(4).split("\t")[0] ?? "").trim();
    if (ruta !== "/dev/null" && ruta.length > 0) return ruta.replace(/^b\//, "");
  }
  const menos = lineas.find((l) => l.startsWith("--- "));
  if (menos !== undefined) {
    const ruta = (menos.slice(4).split("\t")[0] ?? "").trim();
    if (ruta !== "/dev/null" && ruta.length > 0) return ruta.replace(/^a\//, "");
  }
  const cabecera = lineas[0] ?? "";
  const coincidencia = /^diff --git a\/(.+) b\/(.+)$/.exec(cabecera);
  return coincidencia?.[2] ?? null;
}

/**
 * [V100] Parte un volcado de `git diff` (unificado, varios archivos) en un
 * mapa `ruta → sección diff --git` para el panel `Cambios`.
 */
export function diffsPorArchivo(diff: string): Record<string, string> {
  const salida: Record<string, string> = {};
  const texto = diff.replace(/\r\n?/g, "\n");
  if (texto.trim().length === 0) return salida;
  const secciones = texto.split(/^(?=diff --git )/m).filter((s) => s.startsWith("diff --git "));
  for (const seccion of secciones) {
    const ruta = rutaDeSeccion(seccion);
    if (ruta === null) continue;
    salida[ruta] = (salida[ruta] ?? "") + seccion;
  }
  return salida;
}
