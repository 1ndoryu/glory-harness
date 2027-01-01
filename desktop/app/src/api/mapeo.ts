import { etiquetaTiempo } from "../estado/ordenSesiones";
import type {
  DecisionAprobacion,
  MensajeVista,
  PlanCambioVista,
  PlanVista,
  ProveedorModelo,
  Proyecto,
  ResultadoPlan,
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
  creada_en?: string;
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

/** Propuesta de Plan Mode tal como la devuelve el servidor web (`GET /plan`). */
export interface PlanCrudo {
  cambios?: Array<{ ruta?: string; diff?: string; antes?: string; despues?: string }>;
  aplicado?: boolean;
  resumen?: string;
  resultado?: string;
}

/** Acción (tool) recuperada de la conversación (`AccionRecuperada`). */
export interface AccionCruda {
  tool: string;
  ok: boolean;
  resumen: string;
  argumentos_json?: string | null;
  diff?: string | null;
  /** [V97] Salida recortada de la tool (null en filas previas). */
  salida?: string | null;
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
  /** [V98] Archivos que tocó el tramo rebobinado (solo Tauri trae vault). */
  archivos_tramo?: string[];
}

/** Repo del resumen Git de Tauri (`ResumenRepo` en `proyecto/git.rs`). */
export interface ResumenRepoCrudo {
  repo: { ruta: string; prefijo: string };
  est: { rama?: string | null } | null;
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
    actualizada: etiquetaTiempo(conv.actualizada_en),
    creadaEn: conv.creada_en,
    actualizadaEn: conv.actualizada_en,
  };
}

/** Mensaje persistido → mensaje visible (`user` → `usuario`; resto `agente`). */
export function aMensajeVista(mensaje: MensajeCrudo): MensajeVista {
  const esUsuario = mensaje.rol === "user";
  return {
    id: mensaje.id,
    rol: esUsuario ? "usuario" : "agente",
    texto: mensaje.contenido,
    razonamiento: "",
    enCurso: false,
    creadoEn: mensaje.creado_en,
    rebobinable: esUsuario,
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
    salida: accion.salida ?? "",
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

/** Decisión de la app → `respuesta` que espera `responder_aprobacion` de Tauri.
 * [V98] El backend de escritorio aún no distingue sesión/siempre ni nota: las
 * dos formas de permitir mapean a "siempre" (regla en el runtime actual). */
export function respuestaTauri(decision: DecisionAprobacion, _nota?: string): string {
  if (decision === "permitir") return "aprobar";
  if (decision === "permitir_sesion" || decision === "permitir_siempre") return "siempre";
  return "rechazar";
}

/** Decisión de la app → cuerpo de `POST /approvals/:id` del servidor web. */
export function cuerpoAprobacionHttp(
  decision: DecisionAprobacion,
  nota?: string,
): { approved: boolean; siempre?: boolean; sesion?: boolean; nota?: string } {
  if (decision === "rechazar") {
    const limpia = (nota ?? "").trim();
    return limpia.length > 0 ? { approved: false, nota: limpia } : { approved: false };
  }
  if (decision === "permitir_sesion") return { approved: true, sesion: true };
  if (decision === "permitir_siempre") return { approved: true, siempre: true };
  return { approved: true };
}

/** `GET/POST /plan` crudo → propuesta visible. */
export function aPlanVista(crudo: PlanCrudo): PlanVista {
  const cambios: PlanCambioVista[] = (crudo.cambios ?? []).map((c) => ({
    ruta: c.ruta ?? "",
    diff: c.diff ?? "",
    antes: c.antes ?? "",
    despues: c.despues ?? "",
  }));
  return { cambios, aplicado: crudo.aplicado === true, resumen: crudo.resumen ?? "" };
}

/** `POST /plan` crudo → propuesta resultante + resumen legible. */
export function aResultadoPlan(crudo: PlanCrudo): ResultadoPlan {
  return { plan: aPlanVista(crudo), resultado: crudo.resultado ?? "" };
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
