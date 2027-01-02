//! [V107] Preferencias de la app que viajan con la sesión (`24CA-2`/`24CA-1`
//! C3): tema guardado en la config del servidor, comandos personalizados del
//! workspace e historial de prompts del composer. Acciones del store aparte
//! de `tienda.ts` para no engordarla (mismo patrón que `ajustes.ts`).

import { conAviso, estado, setEstado, transporte } from "./nucleo";
import { aplicarTema, esTema, guardarTema } from "./tema";

/** Comandos personalizados del workspace (`.glory/comandos/`) para las sugerencias `/`. */
async function cargarComandos(sesionId: string): Promise<void> {
  const lista = await conAviso(() => transporte.listarComandos(sesionId));
  if (lista !== undefined) setEstado("comandos", lista);
}

/** Adopta el tema guardado en la sesión (`GET /config`) si difiere del local. */
async function sincronizarTema(sesionId: string): Promise<void> {
  const remoto = await conAviso(() => transporte.obtenerTema(sesionId));
  if (remoto === undefined || remoto === null || !esTema(remoto)) return;
  if (remoto === estado.tema) return;
  setEstado("tema", remoto);
  aplicarTema(remoto);
  guardarTema(remoto);
}

/** Flecha ↑: prompt anterior del historial; `null` si no hay más atrás. */
function promptAnterior(): string | null {
  const lista = estado.historialComposer;
  if (lista.length === 0) return null;
  const actual = estado.indiceHistorial;
  if (actual === null) {
    setEstado("indiceHistorial", lista.length - 1);
    return lista[lista.length - 1] ?? null;
  }
  if (actual <= 0) return null;
  setEstado("indiceHistorial", actual - 1);
  return lista[actual - 1] ?? null;
}

/** Flecha ↓: prompt siguiente; tras el último devuelve "" (limpia el área). */
function promptSiguiente(): string | null {
  const actual = estado.indiceHistorial;
  if (actual === null) return null;
  const lista = estado.historialComposer;
  if (actual + 1 >= lista.length) {
    setEstado("indiceHistorial", null);
    return "";
  }
  setEstado("indiceHistorial", actual + 1);
  return lista[actual + 1] ?? null;
}

export const accionesPreferencias = { cargarComandos, sincronizarTema, promptAnterior, promptSiguiente };
