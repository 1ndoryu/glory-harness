import type { MensajeVista, ToolVista, UsoTurnoVista } from "../api/tipos";

/** Pie de uso y modelo que cierra una respuesta del asistente al recargar. */
export interface PieTurno {
  prompt: number;
  completacion: number;
  modelo: string | null;
  creadoEn: string | null;
}

/** Entrada ordenada del chat: mensaje, tarjeta de tool o pie de turno. */
export type EntradaChat =
  | { tipo: "mensaje"; clave: string; mensaje: MensajeVista }
  | { tipo: "tool"; clave: string; tool: ToolVista }
  | { tipo: "pie"; clave: string; pie: PieTurno };

interface UsuarioPersistido {
  ms: number;
}

interface AsistentePersistido {
  pos: number;
  ms: number;
}

interface UsoAnclado {
  uso: UsoTurnoVista;
  ms: number;
}

/** Milisegundos de una fecha ISO; `null` si falta o no parsea (ítem vivo). */
function instante(iso: string | undefined): number | null {
  if (iso === undefined || iso.length === 0) return null;
  const ms = Date.parse(iso);
  return Number.isNaN(ms) ? null : ms;
}

/** `provider/modelo` (o solo el que exista); `null` si no hay ninguno. */
function nombreModelo(uso: UsoTurnoVista): string | null {
  if (uso.provider !== null && uso.modelo !== null) return `${uso.provider}/${uso.modelo}`;
  return uso.modelo ?? uso.provider;
}

/** Último usuario con `ms <= objetivo` (bisección; usuarios en orden). */
function usuarioPrevio(usuarios: UsuarioPersistido[], ms: number): number {
  let lo = 0;
  let hi = usuarios.length - 1;
  let indice = -1;
  while (lo <= hi) {
    const medio = (lo + hi) >> 1;
    const usuario = usuarios[medio];
    if (usuario !== undefined && usuario.ms <= ms) {
      indice = medio;
      lo = medio + 1;
    } else {
      hi = medio - 1;
    }
  }
  return indice;
}

/** Uso que corresponde a cada respuesta persistida (último turno previo). */
function usosPorAsistente(
  asistentes: AsistentePersistido[],
  usos: UsoAnclado[],
): Map<number, UsoAnclado> {
  const asignado = new Map<number, UsoAnclado>();
  let cursor = -1;
  for (const asistente of asistentes) {
    while (cursor + 1 < usos.length && (usos[cursor + 1]?.ms ?? Number.POSITIVE_INFINITY) <= asistente.ms) {
      cursor += 1;
    }
    const uso = usos[cursor];
    if (uso !== undefined) asignado.set(asistente.pos, uso);
  }
  // Solo la última respuesta de cada turno conserva su uso (un turno = un pie).
  const vistos = new Set<UsoAnclado>();
  for (const asistente of [...asistentes].reverse()) {
    const uso = asignado.get(asistente.pos);
    if (uso === undefined) continue;
    if (vistos.has(uso)) asignado.delete(asistente.pos);
    else vistos.add(uso);
  }
  return asignado;
}

function mismaEntrada(previa: EntradaChat | undefined, nueva: EntradaChat): boolean {
  if (previa === undefined || previa.tipo !== nueva.tipo) return false;
  if (previa.tipo === "mensaje" && nueva.tipo === "mensaje") return previa.mensaje === nueva.mensaje;
  if (previa.tipo === "tool" && nueva.tipo === "tool") return previa.tool === nueva.tool;
  if (previa.tipo === "pie" && nueva.tipo === "pie") {
    return (
      previa.pie.prompt === nueva.pie.prompt &&
      previa.pie.completacion === nueva.pie.completacion &&
      previa.pie.modelo === nueva.pie.modelo &&
      previa.pie.creadoEn === nueva.pie.creadoEn
    );
  }
  return false;
}

interface HistorialAgrupado {
  asistentes: AsistentePersistido[];
  porUsuario: Map<number, ToolVista[]>;
  residuales: ToolVista[];
  vivos: MensajeVista[];
  vivas: ToolVista[];
}

/** Separa ítems persistidos (con fecha) de vivos y agrupa tools por usuario. */
function agruparHistorial(mensajes: MensajeVista[], tools: ToolVista[]): HistorialAgrupado {
  const usuarios: UsuarioPersistido[] = [];
  const asistentes: AsistentePersistido[] = [];
  const vivos: MensajeVista[] = [];
  mensajes.forEach((mensaje, pos) => {
    const ms = instante(mensaje.creadoEn);
    if (ms === null) vivos.push(mensaje);
    else if (mensaje.rol === "usuario") usuarios.push({ ms });
    else asistentes.push({ pos, ms });
  });
  const porUsuario = new Map<number, ToolVista[]>();
  const residuales: ToolVista[] = [];
  const vivas: ToolVista[] = [];
  for (const tool of tools) {
    const ms = instante(tool.turnoEn);
    if (ms === null) {
      vivas.push(tool);
      continue;
    }
    const indice = usuarioPrevio(usuarios, ms);
    if (indice < 0) {
      residuales.push(tool);
      continue;
    }
    const lista = porUsuario.get(indice) ?? [];
    lista.push(tool);
    porUsuario.set(indice, lista);
  }
  return { asistentes, porUsuario, residuales, vivos, vivas };
}

/** Pie de una respuesta: uso del turno si lo tiene; si no, solo su hora. */
function pieDe(mensaje: MensajeVista, uso: UsoTurnoVista | undefined): PieTurno {
  return {
    prompt: uso?.prompt ?? 0,
    completacion: uso?.completacion ?? 0,
    modelo: uso === undefined ? null : nombreModelo(uso),
    creadoEn: mensaje.creadoEn ?? null,
  };
}

/**
 * Ordena el chat como el historial legacy: tras cada mensaje `usuario` van
 * las tools de su turno (último usuario con `creadoEn <= turnoEn`) y tras
 * cada respuesta del asistente su pie de uso (último turno con `turnoEn <=
 * creadoEn`; si el turno trae varias respuestas, el uso va en la última).
 * Las tools sin usuario previo quedan al final del historial; los ítems
 * vivos (sin `creadoEn`/`turnoEn`) van después, en su orden de llegada.
 * Reutiliza las entradas sin cambios (`cache`) para que `<For>` no repinte
 * lo estable.
 */
export function construirLinea(
  mensajes: MensajeVista[],
  tools: ToolVista[],
  usosTurno: UsoTurnoVista[],
  cache: Map<string, EntradaChat> = new Map(),
): EntradaChat[] {
  const previas = new Map(cache);
  cache.clear();
  const fila: EntradaChat[] = [];
  const anotar = (entrada: EntradaChat): void => {
    const previa = previas.get(entrada.clave);
    const elegida = previa !== undefined && mismaEntrada(previa, entrada) ? previa : entrada;
    cache.set(elegida.clave, elegida);
    fila.push(elegida);
  };

  const grupo = agruparHistorial(mensajes, tools);
  const usos = usosTurno
    .map((uso) => ({ uso, ms: instante(uso.turnoEn) }))
    .filter((anclado): anclado is UsoAnclado => anclado.ms !== null)
    .sort((a, b) => a.ms - b.ms);
  const ordenados = [...grupo.asistentes].sort((a, b) => a.ms - b.ms || a.pos - b.pos);
  const usoDe = usosPorAsistente(ordenados, usos);

  let indiceUsuario = 0;
  mensajes.forEach((mensaje, pos) => {
    if (instante(mensaje.creadoEn) === null) return;
    anotar({ tipo: "mensaje", clave: `msg-${mensaje.id}`, mensaje });
    if (mensaje.rol === "usuario") {
      for (const tool of grupo.porUsuario.get(indiceUsuario) ?? []) {
        anotar({ tipo: "tool", clave: `tool-${tool.id}`, tool });
      }
      indiceUsuario += 1;
      return;
    }
    anotar({ tipo: "pie", clave: `pie-${mensaje.id}`, pie: pieDe(mensaje, usoDe.get(pos)?.uso) });
  });
  for (const tool of grupo.residuales) anotar({ tipo: "tool", clave: `tool-${tool.id}`, tool });
  for (const mensaje of grupo.vivos) anotar({ tipo: "mensaje", clave: `msg-${mensaje.id}`, mensaje });
  for (const tool of grupo.vivas) anotar({ tipo: "tool", clave: `tool-${tool.id}`, tool });
  return fila;
}
