//! [V101] Panel Ajustes (`24CA-1` C5): agregado del entorno (sentinela,
//! permisos guardados, hooks, MCP, memorias y meta) e interruptor de
//! `[sentinela]`. Proveedores y tema se leen del store (`estado.proveedores`,
//! `estado.tema`): no se duplican aquí.

import { conAviso, estado, setEstado, transporte } from "./nucleo";

async function refrescarAjustes(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const vista = await conAviso(() => transporte.obtenerAjustes(sesionId));
  setEstado("ajustesCargado", true);
  if (vista !== undefined && vista !== null) setEstado("ajustes", vista);
}

async function alternarAjustes(): Promise<void> {
  const abierto = !estado.ajustesAbierto;
  setEstado("ajustesAbierto", abierto);
  if (abierto) await refrescarAjustes();
}

function cerrarAjustes(): void {
  setEstado("ajustesAbierto", false);
}

async function fijarSentinela(habilitada: boolean): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const vista = await conAviso(() =>
    transporte.cambiarAjustes(sesionId, { sentinela_habilitada: habilitada }),
  );
  if (vista !== undefined && vista !== null) setEstado("ajustes", vista);
}

async function quitarPermiso(categoria: string, patron: string): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const vista = await conAviso(() =>
    transporte.cambiarAjustes(sesionId, { quitar_permiso: { categoria, patron } }),
  );
  if (vista !== undefined && vista !== null) setEstado("ajustes", vista);
}

export const accionesAjustes = {
  alternarAjustes,
  cerrarAjustes,
  refrescarAjustes,
  fijarSentinela,
  quitarPermiso,
};
