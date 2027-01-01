/**
 * [V100] Etiquetas de sesión (`24CA-1` C4): texto libre por sesión,
 * persistido en `localStorage` junto al resto de preferencias de la lista.
 * Solo persistencia y validación; las acciones del store viven en
 * `panelDatos.ts` (evita ciclos con `nucleo.ts`).
 */

const CLAVE = "glory-harness:etiquetas";
export const MAX_ETIQUETAS_POR_SESION = 4;
const MAX_LARGO = 24;

/** Etiqueta normalizada (sin espacios sobrantes, acotada); "" si no vale. */
export function normalizarEtiqueta(texto: string): string {
  const limpio = texto.replace(/\s+/g, " ").trim();
  return limpio.length > MAX_LARGO ? limpio.slice(0, MAX_LARGO).trim() : limpio;
}

function mapaValido(crudo: unknown): Record<string, string[]> {
  if (crudo === null || typeof crudo !== "object") return {};
  const salida: Record<string, string[]> = {};
  for (const [sesionId, valor] of Object.entries(crudo as Record<string, unknown>)) {
    if (!Array.isArray(valor)) continue;
    const etiquetas = valor
      .filter((v): v is string => typeof v === "string")
      .map(normalizarEtiqueta)
      .filter((v) => v.length > 0)
      .slice(0, MAX_ETIQUETAS_POR_SESION);
    if (etiquetas.length > 0) salida[sesionId] = [...new Set(etiquetas)];
  }
  return salida;
}

export function etiquetasGuardadas(): Record<string, string[]> {
  try {
    const crudo = window.localStorage.getItem(CLAVE);
    return crudo === null ? {} : mapaValido(JSON.parse(crudo) as unknown);
  } catch {
    return {};
  }
}

export function guardarEtiquetas(mapa: Record<string, string[]>): void {
  try {
    window.localStorage.setItem(CLAVE, JSON.stringify(mapa));
  } catch {
    // Sin almacenamiento la etiqueta vive solo en memoria.
  }
}
