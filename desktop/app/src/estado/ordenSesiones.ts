import type { Sesion } from "../api/tipos";

/**
 * Orden y agrupación de la lista de sesiones, como opencode (orden-sesiones,
 * V93): Reciente (última actividad), Creada (más nueva primero), Nombre (A-Z)
 * y Manual (orden propio arrastrando), con agrupación Ninguna o Estado y
 * sesiones fijadas arriba. Las preferencias viven en localStorage.
 */
export type OrdenSesiones = "reciente" | "creada" | "nombre" | "manual";
export type AgrupacionSesiones = "ninguna" | "estado";
export type EstadoSesion = "curso" | "reciente" | "anterior";

export interface PreferenciasOrden {
  orden: OrdenSesiones;
  agrupacion: AgrupacionSesiones;
  fijadas: string[];
  manual: Record<string, string[]>;
}

export interface ContextoSesiones {
  sesionActivaId: string | null;
  turnoActivo: boolean;
}

export interface GrupoSesiones {
  clave: string;
  titulo: string;
  sesiones: Sesion[];
}

const CLAVE_ORDEN = "glory-harness:orden-sesiones";
const ORDENES: readonly OrdenSesiones[] = ["reciente", "creada", "nombre", "manual"];
const AGRUPACIONES: readonly AgrupacionSesiones[] = ["ninguna", "estado"];
const ORDEN_ESTADOS: readonly EstadoSesion[] = ["curso", "reciente", "anterior"];
const TITULO_ESTADO: Record<EstadoSesion, string> = {
  curso: "En curso",
  reciente: "Recientes",
  anterior: "Anteriores",
};
const DIA_MS = 86_400_000;

export function preferenciasPorDefecto(): PreferenciasOrden {
  return { orden: "reciente", agrupacion: "ninguna", fijadas: [], manual: {} };
}

function esOrden(valor: unknown): valor is OrdenSesiones {
  return typeof valor === "string" && (ORDENES as readonly string[]).includes(valor);
}

function esAgrupacion(valor: unknown): valor is AgrupacionSesiones {
  return typeof valor === "string" && (AGRUPACIONES as readonly string[]).includes(valor);
}

function textos(valor: unknown): string[] {
  return Array.isArray(valor) ? valor.filter((x): x is string => typeof x === "string") : [];
}

/** Preferencias guardadas en localStorage; default si faltan o están rotas. */
export function preferenciasGuardadas(): PreferenciasOrden {
  try {
    const crudo = localStorage.getItem(CLAVE_ORDEN);
    if (crudo === null) return preferenciasPorDefecto();
    const datos: unknown = JSON.parse(crudo);
    if (typeof datos !== "object" || datos === null) return preferenciasPorDefecto();
    const registro = datos as Record<string, unknown>;
    const manual: Record<string, string[]> = {};
    if (typeof registro.manual === "object" && registro.manual !== null) {
      for (const [proyecto, orden] of Object.entries(registro.manual as Record<string, unknown>)) {
        manual[proyecto] = textos(orden);
      }
    }
    return {
      orden: esOrden(registro.orden) ? registro.orden : "reciente",
      agrupacion: esAgrupacion(registro.agrupacion) ? registro.agrupacion : "ninguna",
      fijadas: textos(registro.fijadas),
      manual,
    };
  } catch {
    /* Sin localStorage o JSON roto: se vuelve a las preferencias por defecto. */
    return preferenciasPorDefecto();
  }
}

export function guardarPreferencias(prefs: PreferenciasOrden): void {
  try {
    localStorage.setItem(CLAVE_ORDEN, JSON.stringify(prefs));
  } catch {
    /* Sin localStorage las preferencias siguen vivas en el store. */
  }
}

function dos(n: number): string {
  return String(n).padStart(2, "0");
}

/** Etiqueta compacta de tiempo como opencode: ahora, 4m, 2h, 3d o dd/mm. */
export function etiquetaTiempo(iso: string | undefined, ahora = Date.now()): string {
  if (iso === undefined || iso.length === 0) return "";
  const t = new Date(iso).getTime();
  if (Number.isNaN(t)) return iso.slice(0, 16).replace("T", " ");
  const minutos = Math.max(0, Math.floor((ahora - t) / 60_000));
  if (minutos < 1) return "ahora";
  if (minutos < 60) return `${minutos}m`;
  const horas = Math.floor(minutos / 60);
  if (horas < 24) return `${horas}h`;
  const dias = Math.floor(horas / 24);
  if (dias < 7) return `${dias}d`;
  const fecha = new Date(t);
  return `${dos(fecha.getDate())}/${dos(fecha.getMonth() + 1)}`;
}

function tiempo(iso: string | undefined): number {
  if (iso === undefined) return 0;
  const t = new Date(iso).getTime();
  return Number.isNaN(t) ? 0 : t;
}

function compararReciente(a: Sesion, b: Sesion): number {
  return tiempo(b.actualizadaEn) - tiempo(a.actualizadaEn);
}

function compararCreada(a: Sesion, b: Sesion): number {
  return tiempo(b.creadaEn ?? b.actualizadaEn) - tiempo(a.creadaEn ?? a.actualizadaEn);
}

function compararNombre(a: Sesion, b: Sesion): number {
  return a.titulo.localeCompare(b.titulo, "es", { sensitivity: "base", numeric: true });
}

/** Ordena una lista de sesiones según la preferencia activa. */
export function ordenarSesiones(sesiones: Sesion[], prefs: PreferenciasOrden, proyectoId: string | null): Sesion[] {
  const copia = [...sesiones];
  if (prefs.orden === "manual") {
    const manual = proyectoId !== null ? prefs.manual[proyectoId] ?? [] : [];
    const posicion = (sesion: Sesion): number => {
      const i = manual.indexOf(sesion.id);
      return i < 0 ? Number.MAX_SAFE_INTEGER : i;
    };
    return copia.sort((a, b) => posicion(a) - posicion(b) || compararReciente(a, b) || compararNombre(a, b));
  }
  if (prefs.orden === "creada") return copia.sort((a, b) => compararCreada(a, b) || compararNombre(a, b));
  if (prefs.orden === "nombre") return copia.sort((a, b) => compararNombre(a, b) || compararReciente(a, b));
  return copia.sort((a, b) => compararReciente(a, b) || compararNombre(a, b));
}

/** Estado visible de una sesión para la agrupación por Estado. */
export function estadoDeSesion(sesion: Sesion, ctx: ContextoSesiones, ahora = Date.now()): EstadoSesion {
  if (ctx.turnoActivo && sesion.id === ctx.sesionActivaId) return "curso";
  const t = tiempo(sesion.actualizadaEn);
  if (t > 0 && ahora - t < DIA_MS) return "reciente";
  return "anterior";
}

/** Grupos visibles: Fijadas arriba y, si se pide, por Estado. */
export function gruposDeSesiones(
  sesiones: Sesion[],
  prefs: PreferenciasOrden,
  proyectoId: string | null,
  ctx: ContextoSesiones,
  ahora = Date.now(),
): GrupoSesiones[] {
  const ordenadas = ordenarSesiones(sesiones, prefs, proyectoId);
  const fijadas = ordenadas.filter((s) => prefs.fijadas.includes(s.id));
  const resto = ordenadas.filter((s) => !prefs.fijadas.includes(s.id));
  const grupos: GrupoSesiones[] = [];
  if (fijadas.length > 0) grupos.push({ clave: "fijadas", titulo: "Fijadas", sesiones: fijadas });
  if (prefs.agrupacion === "ninguna") {
    if (resto.length > 0) grupos.push({ clave: "todas", titulo: "", sesiones: resto });
    return grupos;
  }
  for (const estado of ORDEN_ESTADOS) {
    const delEstado = resto.filter((s) => estadoDeSesion(s, ctx, ahora) === estado);
    if (delEstado.length > 0) grupos.push({ clave: estado, titulo: TITULO_ESTADO[estado], sesiones: delEstado });
  }
  return grupos;
}

/** Ids en el orden manual vigente del proyecto (o el reciente si aún no hay orden). */
export function idsEnOrdenManual(prefs: PreferenciasOrden, sesiones: Sesion[], proyectoId: string | null): string[] {
  return ordenarSesiones(sesiones, { ...prefs, orden: "manual" }, proyectoId).map((s) => s.id);
}

/** Mueve una sesión antes o después de otra dentro del orden manual. */
export function moverEnManual(ordenActual: string[], sesionId: string, destinoId: string | null, despues = false): string[] {
  const sin = ordenActual.filter((id) => id !== sesionId);
  if (destinoId === null) return [...sin, sesionId];
  const i = sin.indexOf(destinoId);
  if (i < 0) return [...sin, sesionId];
  const pos = despues ? i + 1 : i;
  return [...sin.slice(0, pos), sesionId, ...sin.slice(pos)];
}
