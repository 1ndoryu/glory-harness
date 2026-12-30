import type {
  DecisionAprobacion,
  MensajeVista,
  ProveedorModelo,
  Proyecto,
  ResumenUsoSesion,
  Sesion,
  ToolVista,
  UsoTurnoVista,
} from "./tipos";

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

/** Mensaje persistido (`MensajePersistido` de Tauri y del servidor web). */
export interface MensajeCrudo {
  id: string;
  rol: string;
  contenido: string;
  /** `creado_en` ISO del mensaje (ancla de tools y pies al recargar). */
  creado_en?: string;
}

/** Acción (tool) recuperada de la conversación (`AccionRecuperada`). */
export interface AccionCruda {
  tool: string;
  ok: boolean;
  resumen: string;
  argumentos_json?: string | null;
  diff?: string | null;
  /** `creado_en` del turno al que pertenece la acción. */
  turno_en?: string;
  turno_id?: string;
}

/** Uso/modelo de un turno (`ultimo_uso` de Tauri y web). */
export interface UsoCrudo {
  provider?: string | null;
  modelo?: string | null;
  tokens_prompt?: number;
  tokens_complecion?: number;
}

/** Uso por turno (`usos_turno` de Tauri y web). */
export interface UsoTurnoCrudo extends UsoCrudo {
  turno_en?: string;
}

/** Respuesta de `cargar_conversacion` (Tauri) y `GET …/messages` (web). */
export interface CargaConversacionCruda {
  id: string;
  titulo: string;
  mensajes?: MensajeCrudo[];
  acciones?: AccionCruda[];
  ultimo_uso?: UsoCrudo | null;
  usos_turno?: UsoTurnoCrudo[];
}

/** Repo del resumen Git de Tauri (`ResumenRepo` en `proyecto/git.rs`). */
export interface ResumenRepoCrudo {
  repo: { ruta: string; prefijo: string };
  est: { rama?: string | null } | null;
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

/** `Workspace` del backend → `Proyecto` de la app (la rama la llena `ramaActiva`). */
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

/** Mensaje persistido → mensaje visible (`user` → `usuario`; resto `agente`). */
export function aMensajeVista(mensaje: MensajeCrudo): MensajeVista {
  return {
    id: mensaje.id,
    rol: mensaje.rol === "user" ? "usuario" : "agente",
    texto: mensaje.contenido,
    razonamiento: "",
    enCurso: false,
    creadoEn: mensaje.creado_en,
  };
}

/** Acción persistida → tarjeta de tool de la vista. */
export function aToolVista(accion: AccionCruda, indice: number): ToolVista {
  return {
    id: `${accion.turno_id ?? "accion"}-${indice}`,
    tool: accion.tool,
    estado: accion.ok ? "ok" : "fallo",
    resumen: accion.resumen,
    diff: accion.diff ?? "",
    argumentos: accion.argumentos_json ?? "",
    turnoEn: accion.turno_en,
  };
}

/** Uso persistido de un turno → uso visible (vacíos del backend → `null`). */
export function aUsoTurnoVista(uso: UsoTurnoCrudo): UsoTurnoVista {
  return {
    turnoEn: uso.turno_en ?? "",
    provider: textoONulo(uso.provider),
    modelo: textoONulo(uso.modelo),
    prompt: uso.tokens_prompt ?? 0,
    completacion: uso.tokens_complecion ?? 0,
  };
}

/** Historial crudo (Tauri o web) → mensajes, tools y usos por turno. */
export function aHistorial(carga: CargaConversacionCruda): {
  mensajes: MensajeVista[];
  tools: ToolVista[];
  usosTurno: UsoTurnoVista[];
} {
  const mensajes = (carga.mensajes ?? []).map(aMensajeVista);
  const usosTurno = (carga.usos_turno ?? []).map(aUsoTurnoVista);
  // Backend antiguo sin `usos_turno`: el `ultimo_uso` se ancla a la última
  // respuesta persistida para que su pie conserve tokens y modelo.
  if (carga.usos_turno === undefined && carga.ultimo_uso !== undefined && carga.ultimo_uso !== null) {
    const ultima = [...mensajes].reverse().find((m) => m.rol === "agente" && m.creadoEn !== undefined);
    usosTurno.push(aUsoTurnoVista({ ...carga.ultimo_uso, turno_en: ultima?.creadoEn ?? "" }));
  }
  return {
    mensajes,
    tools: (carga.acciones ?? []).map(aToolVista),
    usosTurno,
  };
}

/** Texto no vacío o `null` (provider/modelo del backend pueden venir en blanco). */
function textoONulo(valor: string | null | undefined): string | null {
  return valor !== undefined && valor !== null && valor.trim() !== "" ? valor : null;
}

/** Uso y modelo del último turno → resumen restaurado al abrir sesión. */
export function aResumenUso(carga: CargaConversacionCruda): ResumenUsoSesion {
  const turnos = carga.usos_turno ?? [];
  const ultimo = carga.ultimo_uso ?? turnos[turnos.length - 1] ?? null;
  const llamadas = turnos.length > 0 ? turnos.length : ultimo === null ? 0 : 1;
  return {
    provider: textoONulo(ultimo?.provider),
    modelo: textoONulo(ultimo?.modelo),
    prompt: ultimo?.tokens_prompt ?? 0,
    completacion: ultimo?.tokens_complecion ?? 0,
    llamadas,
  };
}

/** Rama del repo raíz del área activa según `workspace_git_resumen`. */
export function ramaDeResumen(repos: ResumenRepoCrudo[]): string {
  const raiz = repos.find((r) => r.repo.prefijo === "");
  if (raiz !== undefined && (raiz.est?.rama ?? "") !== "") return raiz.est?.rama ?? "";
  const otro = repos.find((r) => (r.est?.rama ?? "") !== "");
  return otro?.est?.rama ?? "";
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


/** Catálogo de modelos que conoce el front; respaldo web mientras
 * GET /providers no incluya modelos (el mock también lo usa). */
export const PROVEEDORES_CONOCIDOS: ProveedorModelo[] = [
  { id: "opencode-go", modelos: ["hy4-flash", "hy4-pro"], claves: 0 },
  { id: "deepseek", modelos: ["deepseek-v4-flash"], claves: 0 },
  { id: "groq", modelos: ["qwen/qwen3.8-27b"], claves: 0 },
];

export interface ProveedorWebCrudo {
  nombre: string;
  disponible: boolean;
  modelos?: string[];
}

/** GET /providers web → catálogo; modelos del servidor o del respaldo. */
export function aProveedoresWeb(crudos: ProveedorWebCrudo[]): ProveedorModelo[] {
  return crudos.map((p) => {
    const conocido = PROVEEDORES_CONOCIDOS.find((k) => k.id === p.nombre);
    const delServidor = p.modelos ?? [];
    return {
      id: p.nombre,
      modelos: delServidor.length > 0 ? [...delServidor] : conocido !== undefined ? [...conocido.modelos] : [],
      claves: p.disponible ? 1 : 0,
    };
  });
}

/** Respuesta de compactar (Tauri `ResumenCompactacion` y web `POST /compactar`). */
export interface ResumenCompactacion {
  compactado: boolean;
  motivo: string | null;
  tokens_antes: number;
  tokens_despues: number;
  ahorro_pct: number;
  ocupacion_pct: number;
  tramos: number;
}

/** Resumen legible para el aviso de la app tras compactar. */
export function textoCompactacion(r: ResumenCompactacion): string {
  if (!r.compactado) return "sin compactar: " + (r.motivo ?? "sin cambios");
  const ahorro = Math.round(r.ahorro_pct);
  const ocupacion = Math.round(r.ocupacion_pct);
  return (
    "contexto compactado: " +
    r.tokens_antes +
    " → " +
    r.tokens_despues +
    " tokens (ahorro " +
    ahorro +
    "%) · ctx " +
    ocupacion +
    "%"
  );
}
