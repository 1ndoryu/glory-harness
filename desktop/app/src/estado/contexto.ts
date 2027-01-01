//! [V99] Panel `/context` (`24CA-1` C3): desglose de la ventana de contexto y
//! umbral de auto-compactación. El evento `contexto_detalle` actualiza el
//! desglose en vivo; al abrir el panel se pide `GET /contexto` para tener
//! también el umbral y el estado tras recargar.

import { conAviso, estado, setEstado, transporte } from "./nucleo";

async function refrescarContexto(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const vista = await conAviso(() => transporte.obtenerContexto(sesionId));
  if (vista !== undefined && vista !== null) setEstado("contexto", vista);
}

async function alternarContexto(): Promise<void> {
  const abierto = !estado.contextoAbierto;
  setEstado("contextoAbierto", abierto);
  if (abierto) await refrescarContexto();
}

function cerrarContexto(): void {
  setEstado("contextoAbierto", false);
}

async function cambiarPctCompactar(pct: number): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  await conAviso(() => transporte.cambiarPctCompactar(sesionId, pct));
  await refrescarContexto();
}

export const accionesContexto = { alternarContexto, cerrarContexto, refrescarContexto, cambiarPctCompactar };
