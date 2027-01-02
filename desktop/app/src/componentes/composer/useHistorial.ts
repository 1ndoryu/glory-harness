import { acciones } from "../../estado/tienda";

/**
 * [V107] Teclas ↑/↓ del composer (`24CA-1` C3, historial de prompts): con la
 * lista de sugerencias cerrada y el cursor en el borde del texto, ↑ trae el
 * prompt anterior y ↓ el siguiente (vacía al pasar del último). Dentro de un
 * texto multilínea las flechas siguen moviendo el cursor entre líneas.
 *
 * El evento llega delegado por Solid (`onKeyDown`), así que el área de texto
 * se toma de `target` (el elemento que disparó la tecla), no de `currentTarget`.
 */
export function alTeclaHistorial(
  evento: KeyboardEvent,
  setTexto: (valor: string) => void,
): boolean {
  if (evento.key !== "ArrowUp" && evento.key !== "ArrowDown") return false;
  const area = evento.target as HTMLTextAreaElement | null;
  if (area === null || typeof area.selectionStart !== "number") return false;
  const { selectionStart: inicio, selectionEnd: fin, value } = area;
  if (inicio !== fin) return false;
  if (evento.key === "ArrowUp" && value.slice(0, inicio).includes("\n")) return false;
  if (evento.key === "ArrowDown" && value.slice(fin).includes("\n")) return false;
  const nuevo = evento.key === "ArrowUp" ? acciones.promptAnterior() : acciones.promptSiguiente();
  if (nuevo === null) return false;
  evento.preventDefault();
  setTexto(nuevo);
  return true;
}
