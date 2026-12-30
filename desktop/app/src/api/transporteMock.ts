import type { TransporteApp } from "./transporteApp";
import type {
  AgenteEvento,
  DecisionAprobacion,
  ModoAgente,
  OpcionesTurno,
  ProveedorModelo,
  Proyecto,
  Sesion,
  SesionAbierta,
  SeleccionModelo,
} from "./tipos";
import { PROVEEDORES_CONOCIDOS } from "./mapeo";

type Oyente = (evento: AgenteEvento) => void;
type Paso = [retraso: number, evento: AgenteEvento];

const PROYECTOS: Proyecto[] = [
  { id: "p-gh", nombre: "glory-harness", ruta: "~/area-trabajo/glory-harness", rama: "main", fijado: true },
  { id: "p-sen", nombre: "sentinela", ruta: "~/area-trabajo/sentinela", rama: "main", fijado: false },
];

const SESIONES: Sesion[] = [
  { id: "s-1", proyectoId: "p-gh", titulo: "Hito V66: bench-v2 y A/B sentinela", actualizada: "hace 4 min" },
  { id: "s-2", proyectoId: "p-gh", titulo: "Pistas de edición en file_patch", actualizada: "ayer" },
  { id: "s-3", proyectoId: "p-sen", titulo: "Lenguaje::Py en sentinela-core", actualizada: "ayer" },
];

const PROVEEDORES_MOCK: ProveedorModelo[] = PROVEEDORES_CONOCIDOS.map((p, i) => ({
  ...p,
  modelos: [...p.modelos],
  claves: i < 2 ? 1 : 0,
}));

const ARCHIVOS_MOCK = [
  "cli/src/main.rs",
  "cli/src/ui/tui/bloques.rs",
  "core/src/nucleo/prompt.rs",
  "desktop/app/src/App.tsx",
  "desktop/app/src/componentes/Composer.tsx",
  "desktop/app/src/estado/tienda.ts",
];

const DIFF_EJEMPLO = "@@ -12,3 +12,4 @@\n-const viejo = 1;\n+const nuevo = 1;\n+const extra = 2;";

interface Sala {
  oyentes: Map<string, Set<Oyente>>;
  temporizadores: Map<string, number[]>;
  continuaciones: Map<string, () => void>;
  secuencia: number;
}

function crearSala(): Sala {
  return { oyentes: new Map(), temporizadores: new Map(), continuaciones: new Map(), secuencia: 0 };
}

/** Guion de un turno normal: razonamiento, tools, tokens, uso y cierre. */
function guionNormal(turnoId: string, texto: string): Paso[] {
  return [
    [40, { tipo: "razonamiento_delta", texto: "Reviso el workspace y el pedido. " }],
    [120, { tipo: "razonamiento", texto: "Reviso el workspace y el pedido; después edito y verifico." }],
    [200, { tipo: "tool_start", tool: "file_read", argumentos: { ruta: "core/src/nucleo/prompt.rs" } }],
    [320, { tipo: "tool_result", tool: "file_read", ok: true, resumen: "leído core/src/nucleo/prompt.rs (42 líneas)" }],
    [420, { tipo: "token", texto: "Listo: " }],
    [470, { tipo: "token", texto: `anotado «${texto.slice(0, 48)}». ` }],
    [540, { tipo: "tool_start", tool: "file_patch", argumentos: { ruta: "core/src/nucleo/prompt.rs" } }],
    [680, { tipo: "tool_result", tool: "file_patch", ok: true, resumen: "1 archivo, +2 −1", diff: DIFF_EJEMPLO }],
    [760, { tipo: "usage", tokens_prompt: 1840, tokens_complecion: 96, ocupacion_pct: 18.4, provider: "opencode-go", modelo: "hy4-flash" }],
    [770, { tipo: "usage_cache", tokens_cache: 1536 }],
    [840, { tipo: "token", texto: "Verificado con los tests del módulo." }],
    [900, { tipo: "done", turno_id: turnoId }],
  ];
}

/** Guion con aprobación inline: se corta en `peticion_aprobacion` y sigue al responder. */
function guionConAprobacion(aprobacionId: string): Paso[] {
  return [
    [60, { tipo: "razonamiento", texto: "El comando pide confirmación explícita." }],
    [160, { tipo: "token", texto: "Necesito permiso para ejecutar el comando. " }],
    [240, { tipo: "peticion_aprobacion", id: aprobacionId, tool: "comando", argumentos: { comando: "rm -rf build" }, clasificacion: "comando:*" }],
  ];
}

function cierreAprobado(turnoId: string): Paso[] {
  return [
    [80, { tipo: "tool_start", tool: "comando", argumentos: { comando: "rm -rf build" } }],
    [200, { tipo: "tool_result", tool: "comando", ok: true, resumen: "salida 0, sin salida" }],
    [300, { tipo: "token", texto: "Comando ejecutado." }],
    [360, { tipo: "done", turno_id: turnoId }],
  ];
}

function cierreRechazado(turnoId: string): Paso[] {
  return [
    [80, { tipo: "permiso_denegado", tool: "comando", motivo: "denegada_por_usuario" }],
    [200, { tipo: "token", texto: "Entendido: no ejecuto el comando." }],
    [260, { tipo: "done", turno_id: turnoId }],
  ];
}

function emitir(sala: Sala, sesionId: string, evento: AgenteEvento): void {
  const conjunto = sala.oyentes.get(sesionId);
  if (conjunto === undefined) return;
  for (const oyente of [...conjunto]) oyente(evento);
}

function programar(sala: Sala, sesionId: string, retraso: number, evento: AgenteEvento): void {
  const id = window.setTimeout(() => emitir(sala, sesionId, evento), retraso);
  const lista = sala.temporizadores.get(sesionId) ?? [];
  lista.push(id);
  sala.temporizadores.set(sesionId, lista);
}

function programarPasos(sala: Sala, sesionId: string, pasos: Paso[]): void {
  for (const [retraso, evento] of pasos) programar(sala, sesionId, retraso, evento);
}

function limpiar(sala: Sala, sesionId: string): void {
  for (const id of sala.temporizadores.get(sesionId) ?? []) window.clearTimeout(id);
  sala.temporizadores.delete(sesionId);
}

function enviarTurno(sala: Sala, sesionId: string, texto: string): string {
  sala.secuencia += 1;
  const turnoId = `t-${sala.secuencia}`;
  const pidePermiso = /\brm\s|\bborrar\b|\beliminar\b/i.test(texto);
  if (!pidePermiso) {
    programarPasos(sala, sesionId, guionNormal(turnoId, texto));
    return turnoId;
  }
  const aprobacionId = `ap-${sala.secuencia}`;
  sala.continuaciones.set(aprobacionId, () => programarPasos(sala, sesionId, cierreAprobado(turnoId)));
  programarPasos(sala, sesionId, guionConAprobacion(aprobacionId));
  return turnoId;
}

function responderAprobacion(sala: Sala, sesionId: string, aprobacionId: string, decision: DecisionAprobacion): void {
  const continuar = sala.continuaciones.get(aprobacionId);
  sala.continuaciones.delete(aprobacionId);
  if (decision === "rechazar") {
    programarPasos(sala, sesionId, cierreRechazado(`t-${sala.secuencia}`));
    return;
  }
  continuar?.();
}

function suscribir(sala: Sala, sesionId: string, alRecibir: Oyente): () => void {
  const conjunto = sala.oyentes.get(sesionId) ?? new Set<Oyente>();
  conjunto.add(alRecibir);
  sala.oyentes.set(sesionId, conjunto);
  return () => {
    conjunto.delete(alRecibir);
    if (conjunto.size === 0) sala.oyentes.delete(sesionId);
  };
}

function crearSesion(sala: Sala, proyectoId: string, titulo: string): Sesion {
  sala.secuencia += 1;
  const sesion: Sesion = { id: `s-nueva-${sala.secuencia}`, proyectoId, titulo, actualizada: "ahora" };
  SESIONES.unshift(sesion);
  return { ...sesion };
}

function abrirSesion(sesionId: string): SesionAbierta {
  const sesion = SESIONES.find((s) => s.id === sesionId);
  if (sesion === undefined) throw new Error(`sesión desconocida: ${sesionId}`);
  return {
    sesion: { ...sesion },
    mensajes: [],
    tools: [],
    uso: { provider: null, modelo: null, prompt: 0, completacion: 0, llamadas: 0 },
    usosTurno: [],
  };
}

export function crearTransporteMock(): TransporteApp {
  const sala = crearSala();
  let proyectoActivo = "p-gh";
  return {
    nombre: "mock",
    listarProyectos: async () => PROYECTOS.map((p) => ({ ...p })),
    listarSesiones: async (proyectoId: string) => {
      proyectoActivo = proyectoId;
      return SESIONES.filter((s) => s.proyectoId === proyectoId).map((s) => ({ ...s }));
    },
    crearSesion: async (proyectoId: string, titulo = "Nueva sesión") => crearSesion(sala, proyectoId, titulo),
    abrirSesion: async (sesionId: string) => abrirSesion(sesionId),
    ramaActiva: async () => PROYECTOS.find((p) => p.id === proyectoActivo)?.rama ?? "",
    enviarTurno: async (sesionId: string, texto: string, _opciones: OpcionesTurno) => enviarTurno(sala, sesionId, texto),
    cancelarTurno: async (sesionId: string, _turnoId: string) => {
      limpiar(sala, sesionId);
      emitir(sala, sesionId, { tipo: "error", mensaje: "turno interrumpido por el usuario", retryable: true });
    },
    responderAprobacion: async (sesionId: string, aprobacionId: string, decision: DecisionAprobacion) => {
      responderAprobacion(sala, sesionId, aprobacionId, decision);
    },
    suscribirEventos: (sesionId: string, alRecibir: Oyente) => suscribir(sala, sesionId, alRecibir),
    cambiarModo: async (_sesionId: string, _modo: ModoAgente) => undefined,
    listarProveedores: async (_sesionId: string) =>
      PROVEEDORES_MOCK.map((p) => ({ ...p, modelos: [...p.modelos] })),
    cambiarModelo: async (_sesionId: string, _seleccion: SeleccionModelo) => undefined,
    compactar: async (_sesionId: string) =>
      "contexto compactado: 1840 → 620 tokens (ahorro 66%) · ctx 12%",
    buscarArchivos: async (_sesionId: string, consulta: string) => {
      const q = consulta.trim().toLowerCase();
      const entradas = ARCHIVOS_MOCK.filter((r) => r.toLowerCase().includes(q))
        .slice(0, 8)
        .map((ruta) => ({
          ruta,
          nombre: ruta.split("/").pop() ?? ruta,
          tipo: "archivo",
          tamano: 1200,
          modificado_en: null,
          ignorado: false,
          hijos: null,
        }));
      return { consulta, entradas, truncado: false, excluidas: [] };
    },
    cerrar: () => {
      for (const sesionId of [...sala.temporizadores.keys()]) limpiar(sala, sesionId);
      sala.oyentes.clear();
      sala.continuaciones.clear();
    },
  };
}
