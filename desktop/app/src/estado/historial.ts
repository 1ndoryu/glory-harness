/**
 * [V107] Historial de prompts del composer (`24CA-1` C3): las flechas ↑/↓ del
 * área de texto recorren los últimos mensajes enviados, persistidos en
 * `localStorage` como las etiquetas. Solo datos; el recorrido vive en
 * `tienda.ts` y la tecla en `componentes/composer/useHistorial.ts`.
 */

const CLAVE = "glory-harness:historial";
/** Tope de entradas guardadas: cubre una sesión de trabajo sin crecer sin fin. */
export const MAX_HISTORIAL = 50;
const MAX_LARGO = 4_000;

function listaValida(crudo: unknown): string[] {
  if (!Array.isArray(crudo)) return [];
  return crudo
    .filter((v): v is string => typeof v === "string")
    .map((v) => v.trim())
    .filter((v) => v.length > 0)
    .map((v) => (v.length > MAX_LARGO ? v.slice(0, MAX_LARGO) : v))
    .slice(-MAX_HISTORIAL);
}

export function historialGuardado(): string[] {
  try {
    const crudo = window.localStorage.getItem(CLAVE);
    return crudo === null ? [] : listaValida(JSON.parse(crudo) as unknown);
  } catch (error) {
    console.warn("historial del composer ilegible", error);
    return [];
  }
}

export function guardarHistorial(lista: string[]): void {
  try {
    window.localStorage.setItem(CLAVE, JSON.stringify(lista.slice(-MAX_HISTORIAL)));
  } catch {
    // Sin almacenamiento el historial vive solo en memoria.
  }
}

/** Añade un prompt al final (sin duplicar el último) y devuelve la lista nueva. */
export function agregarAlHistorial(lista: string[], texto: string): string[] {
  const limpio = texto.trim().slice(0, MAX_LARGO);
  if (limpio.length === 0) return lista;
  const sinUltimo = lista[lista.length - 1] === limpio ? lista.slice(0, -1) : lista;
  return [...sinUltimo, limpio].slice(-MAX_HISTORIAL);
}
