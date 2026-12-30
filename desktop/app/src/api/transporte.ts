import type { TransporteApp } from "./transporteApp";
import { crearTransporteHttpSse } from "./transporteHttpSse";
import { crearTransporteMock } from "./transporteMock";
import { crearTransporteTauri, hayTauri } from "./transporteTauri";

export type { TransporteApp } from "./transporteApp";

function parametro(nombre: string): string | null {
  return new URLSearchParams(window.location.search).get(nombre);
}

/**
 * Elige el adaptador según el entorno sin tocar componentes:
 * - dentro de Tauri (`window.__TAURI__`) → `transporteTauri` (IPC + eventos);
 * - con `?transporte=http` o `?servidor=<url>` → `transporteHttpSse` (REST + SSE);
 * - en desarrollo normal → `transporteMock`.
 */
export function crearTransporte(): TransporteApp {
  if (hayTauri()) return crearTransporteTauri();
  const servidor = parametro("servidor");
  if (parametro("transporte") === "http" || servidor !== null) {
    return crearTransporteHttpSse(servidor ?? "");
  }
  return crearTransporteMock();
}
