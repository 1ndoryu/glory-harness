/**
 * [V100] Lectura del código porcelain de Git (`XY ruta`) para el panel
 * `Cambios`: si está preparado, si tiene cambios sin preparar y la etiqueta
 * legible del estado.
 */

/** `true` si el archivo tiene cambios en el índice (columna X distinta de espacio/`?`). */
export function esPreparado(estado: string): boolean {
  const x = estado.charAt(0);
  return x !== " " && x !== "?" && x !== "!";
}

/** `true` si el archivo no está seguido por Git (`??`). */
export function esSinSeguir(estado: string): boolean {
  return estado === "??";
}

/** `true` si hay cambios en el árbol de trabajo aún sin preparar (columna Y). */
export function tieneSinPreparar(estado: string): boolean {
  if (esSinSeguir(estado)) return false;
  const y = estado.charAt(1);
  return y !== " " && y !== "";
}

/** Clase ASCII del estado porcelain para `data-clase` (colores por CSS). */
export function claseEstadoGit(estado: string): string {
  const x = estado.charAt(0);
  const y = estado.charAt(1);
  if (estado === "??") return "nuevo";
  if (x === "U" || y === "U" || estado === "AA" || estado === "DD") return "conflicto";
  const letras = new Set([x, y].filter((c) => c !== " " && c !== ""));
  if (letras.has("R")) return "renombrado";
  if (letras.has("A")) return "anadido";
  if (letras.has("D")) return "borrado";
  if (letras.has("M") || letras.has("T")) return "modificado";
  return "otro";
}

/** Etiqueta legible del estado porcelain (`M `, ` M`, `MM`, `??`, `A `, …). */
export function etiquetaEstadoGit(estado: string): string {
  const x = estado.charAt(0);
  const y = estado.charAt(1);
  if (estado === "??") return "nuevo sin seguir";
  if (x === "U" || y === "U" || estado === "AA" || estado === "DD") return "conflicto";
  const letras = new Set([x, y].filter((c) => c !== " " && c !== ""));
  if (letras.has("R")) return "renombrado";
  if (letras.has("A")) return "añadido";
  if (letras.has("D")) return "borrado";
  if (letras.has("M") || letras.has("T")) return "modificado";
  return "cambiado";
}

/** Resumen corto de las dos columnas (`preparado` / `sin preparar`). */
export function resumenEstadoGit(estado: string): string {
  if (esSinSeguir(estado)) return "sin seguir";
  const partes: string[] = [];
  if (esPreparado(estado)) partes.push("preparado");
  if (tieneSinPreparar(estado)) partes.push("sin preparar");
  return partes.length > 0 ? partes.join(" · ") : "sin cambios";
}
