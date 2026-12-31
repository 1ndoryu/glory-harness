import { ErrorNota } from "./errores.ts";
import type { Nota } from "./modelo.ts";

/**
 * Carga notas `id|texto|etiquetas` desde texto.
 * Contrato completo en docs/contrato.md.
 */
export function cargarNotas(texto: string): Nota[] {
  const notas: Nota[] = [];
  const lineas = texto.split("\n").filter((linea) => linea.trim() !== "");
  for (let i = 0; i < lineas.length; i++) {
    const campos = lineas[i].split("|").map((campo) => campo.trim());
    if (campos.length !== 3) {
      throw new ErrorNota("campos", i + 1);
    }
    const id = parseInt(campos[0], 10);
    if (Number.isNaN(id)) {
      throw new ErrorNota("id", i + 1);
    }
    if (campos[1] === "") {
      throw new ErrorNota("texto", i + 1);
    }
    const etiquetas =
      campos[2] === "" ? [] : campos[2].split(",").map((etiqueta) => etiqueta.trim());
    notas.push({ id, texto: campos[1], etiquetas });
  }
  return notas;
}

/**
 * Lista las notas ordenadas por id como `id|texto|etiquetas`.
 * Contrato completo en docs/contrato.md.
 */
export function listarNotas(notas: Nota[]): string {
  return notas
    .slice()
    .sort((a, b) => String(a.id).localeCompare(String(b.id)))
    .map((nota) => `${nota.id}|${nota.texto}|${nota.etiquetas.join(",")}`)
    .join("\n");
}

/**
 * Resume la cantidad de notas y de etiquetas como `TOTAL|n` y `etiqueta|conteo`.
 * Contrato completo en docs/contrato.md.
 */
export function resumirNotas(notas: Nota[]): string {
  const conteo = new Map<string, number>();
  for (const nota of notas) {
    for (const etiqueta of nota.etiquetas) {
      conteo.set(etiqueta, (conteo.get(etiqueta) ?? 0) + 1);
    }
  }
  const lineas = [`TOTAL|${notas.length}`];
  for (const [etiqueta, total] of conteo) {
    lineas.push(`${etiqueta}|${total}`);
  }
  return lineas.join("\n");
}
