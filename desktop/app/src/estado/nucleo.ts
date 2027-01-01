//! [V99] Núcleo compartido del store: estado, setEstado, transporte y helpers
//! que usan tanto `tienda.ts` como los módulos de acciones (`cola.ts`,
//! `contexto.ts`), sin imports en ciclo.

import { createStore } from "solid-js/store";
import { crearTransporte } from "../api/transporte";
import { estadoInicial, type EstadoApp } from "./estado";
import type { ContextoEventos } from "./eventos";

export const transporte = crearTransporte();
export const [estado, setEstado] = createStore<EstadoApp>(estadoInicial());

let secuencia = 0;

export const siguienteId = (prefijo: string): string => {
  secuencia += 1;
  return `${prefijo}-${secuencia}`;
};

export const contexto: ContextoEventos = { estado, setEstado, siguienteId };

export function setError(error: unknown): void {
  const texto = error instanceof Error ? error.message : String(error);
  setEstado("aviso", { tipo: "error", texto });
}

export async function conAviso<T>(tarea: () => Promise<T>): Promise<T | undefined> {
  try {
    return await tarea();
  } catch (error) {
    setError(error);
    return undefined;
  }
}
