import type { DecisionAprobacion, Proyecto, Sesion } from "./tipos";

/**
 * Formas crudas que comparten Tauri (`desktop/src-tauri`) y el servidor web
 * (`cli/src/comandos/web/`): `Workspace` e `InfoConversacion` serializados.
 */
export interface WorkspaceCrudo {
  id: string;
  nombre: string;
  ruta: string;
  fijado?: boolean;
}

export interface ConversacionCruda {
  id: string;
  titulo: string;
  archivada?: boolean;
  actualizada_en?: string;
  workspace_id?: string | null;
}

/** Fecha ISO del backend → etiqueta corta para la lista de sesiones. */
export function fechaCorta(iso: string | undefined): string {
  if (iso === undefined || iso.length === 0) return "";
  const fecha = new Date(iso);
  if (Number.isNaN(fecha.getTime())) return iso.slice(0, 16).replace("T", " ");
  const dos = (n: number): string => String(n).padStart(2, "0");
  const dia = `${dos(fecha.getDate())}/${dos(fecha.getMonth() + 1)}`;
  return `${dia} ${dos(fecha.getHours())}:${dos(fecha.getMinutes())}`;
}

/** `Workspace` del backend → `Proyecto` de la app (la rama llega en F2). */
export function aProyecto(workspace: WorkspaceCrudo): Proyecto {
  return {
    id: workspace.id,
    nombre: workspace.nombre,
    ruta: workspace.ruta,
    rama: "",
    fijado: workspace.fijado === true,
  };
}

/** `InfoConversacion` del backend → `Sesion` de la app. */
export function aSesion(conv: ConversacionCruda, proyectoId: string): Sesion {
  return {
    id: conv.id,
    proyectoId: conv.workspace_id ?? proyectoId,
    titulo: conv.titulo,
    actualizada: fechaCorta(conv.actualizada_en),
  };
}

/** Texto legible de un error capturado (Error, cadena o valor suelto). */
export function mensajeDe(error: unknown): string {
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  return JSON.stringify(error);
}

/** Decisión de la app → `respuesta` que espera `responder_aprobacion` de Tauri. */
export function respuestaTauri(decision: DecisionAprobacion): string {
  if (decision === "permitir") return "aprobar";
  if (decision === "permitir_siempre") return "siempre";
  return "rechazar";
}

/** Decisión de la app → cuerpo de `POST /approvals/:id` del servidor web. */
export function cuerpoAprobacionHttp(decision: DecisionAprobacion): {
  approved: boolean;
  siempre: boolean;
} {
  return {
    approved: decision !== "rechazar",
    siempre: decision === "permitir_siempre",
  };
}
