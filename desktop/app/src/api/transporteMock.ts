import type { TransporteApp } from "./transporteApp";
import type {
  AgenteEvento,
  DecisionAprobacion,
  MensajeVista,
  ModoAgente,
  OpcionesTurno,
  ProveedorModelo,
  Proyecto,
  Sesion,
  SesionAbierta,
  SeleccionModelo,
  ToolVista,
  UsoTurnoVista,
} from "./tipos";
import { PROVEEDORES_CONOCIDOS } from "./mapeo";

type Oyente = (evento: AgenteEvento) => void;
type Paso = [retraso: number, evento: AgenteEvento];

/** Sesión sembrada con historial rico para `dev:mock` (24CA-1 F3a). */
const SESION_RICA = "s-1";
const APROBACION_RICA = "ap-rico";

const PROYECTOS: Proyecto[] = [
  { id: "p-gh", nombre: "glory-harness", ruta: "~/area-trabajo/glory-harness", rama: "main", fijado: true },
  { id: "p-sen", nombre: "sentinela", ruta: "~/area-trabajo/sentinela", rama: "main", fijado: false },
];

/** Sesiones sembradas: reciente, creada y nombre dan tres órdenes distintos. */
const SESIONES: Sesion[] = [
  { id: "s-1", proyectoId: "p-gh", titulo: "Hito V66: bench-v2 y A/B sentinela", actualizada: "4m", creadaEn: hace(3 * 1440), actualizadaEn: hace(4) },
  { id: "s-2", proyectoId: "p-gh", titulo: "Pistas de edición en file_patch", actualizada: "1d", creadaEn: hace(5 * 1440), actualizadaEn: hace(26 * 60) },
  { id: "s-3", proyectoId: "p-gh", titulo: "WANDORI-OS: identidad de la app", actualizada: "2h", creadaEn: hace(1440), actualizadaEn: hace(2 * 60) },
  { id: "s-4", proyectoId: "p-sen", titulo: "Lenguaje::Py en sentinela-core", actualizada: "1d", creadaEn: hace(3 * 1440), actualizadaEn: hace(26 * 60) },
  { id: "s-5", proyectoId: "p-sen", titulo: "Regla supresion-sin-uso", actualizada: "3h", creadaEn: hace(2 * 1440), actualizadaEn: hace(3 * 60) },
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

const DIFF_PARCHE = [
  "@@ -18,7 +18,12 @@ fn pintar(&mut self) -> Result<()> {",
  "-        self.terminal.draw(|f| self.dibujar(f))?;",
  "+        if !self.sucio {",
  "+            return Ok(());",
  "+        }",
  "+        self.sucio = false;",
  "+        self.terminal.draw(|f| self.dibujar(f))?;",
  "         Ok(())",
].join("\n");

const DIFF_ESCRITURA = [
  "@@ -1,2 +1,6 @@",
  "+/// Marca de repintado pendiente (V60b): solo se pinta si cambió algo.",
  "+#[derive(Default)]",
  "+pub(crate) struct Sucio(pub bool);",
].join("\n");

/** Instante ISO de hace `minutos` (el historial sembrado se ancla al abrir). */
function hace(minutos: number): string {
  return new Date(Date.now() - minutos * 60_000).toISOString();
}

function mensajesRicos(): MensajeVista[] {
  return [
    {
      id: "m-1",
      rol: "usuario",
      texto: "Mide el arranque en frío y el repintado del bucle; dime dónde se va el tiempo.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(22),
    },
    {
      id: "m-2",
      rol: "agente",
      texto:
        "Medí el arranque (4 ms frente a 9 ms de la referencia) y el bucle repinta en cada tick aunque nada cambie. Propongo dos cambios: repintar solo bajo cambio y podar el prompt de ingeniería.",
      razonamiento:
        "El pedido es rendimiento: primero mido el arranque con el binario release y después reviso el bucle de pintado en cli/src/ui/tui/bucle.rs para ver si repinta en cada tick.",
      enCurso: false,
      creadoEn: hace(21),
    },
    {
      id: "m-3",
      rol: "usuario",
      texto: "Aplica el repintado solo bajo cambio y pásale los tests del módulo.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(15),
    },
    {
      id: "m-4",
      rol: "agente",
      texto:
        "Hecho: el repintado solo ocurre cuando hay cambio. Queda verificar con los tests.\n\n| Archivo | Cambio |\n|---|---|\n| `worker.rs` | marca `sucio` en tecla, ratón y red |\n| `bucle.rs` | repinta solo si `sucio` |\n\n```rust\nif !self.sucio {\n    return Ok(());\n}\nself.terminal.draw(|f| self.dibujar(f))?;\n```\n\nVer [la guía](https://example.com/glory-harness) para más detalle; y <b>esto no es HTML</b>.\n\n- Tabla con alineación\n- Bloque de código resaltado\n\n> Cita de cierre.",
      razonamiento:
        "Toco worker.rs y bucle.rs: marco sucio en tecla, ratón, redimensionado y red; después corro los tests de la TUI.",
      enCurso: false,
      creadoEn: hace(14),
    },
    {
      id: "m-5",
      rol: "agente",
      texto: "76/76 tests de la TUI en verde; el flake de cancelación queda anotado para V79.",
      razonamiento: "Los tests pasan salvo un flake de cancelación que ya existía; lo anoto.",
      enCurso: false,
      creadoEn: hace(13),
    },
    {
      id: "m-6",
      rol: "usuario",
      texto: "Perfecto. Resume el estado y deja el siguiente paso apuntado.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(6),
    },
    {
      id: "m-7",
      rol: "agente",
      texto:
        "Estado: repintado bajo cambio aplicado y verificado. Siguiente paso: correr bench-v2 con el binario nuevo y comparar con la referencia.",
      razonamiento: "Resumo y cierro con el siguiente paso: medir el bench-v2 con el binario nuevo.",
      enCurso: false,
      creadoEn: hace(5),
    },
  ];
}

/** [V97] Fábrica de una tool rica del mock (salida y diff incluidos). */
function toolRica(
  id: string,
  tool: string,
  estado: ToolVista["estado"],
  resumen: string,
  diff: string,
  salida: string,
  argumentos: string,
  turnoEn: string,
): ToolVista {
  return { id, tool, estado, resumen, diff, salida, argumentos, turnoEn };
}

function toolsRicas(): ToolVista[] {
  return [
    toolRica("t-1", "file_read", "ok", "leído cli/src/ui/tui/bucle.rs (312 líneas)", "", "1→//! Bucle de la TUI: entrada, pintado y despacho de eventos.\n2→pub fn ejecutar(&mut self) -> Result<()> { … }", '{\n  "ruta": "cli/src/ui/tui/bucle.rs"\n}', hace(21.6)),
    toolRica("t-2", "file_search", "ok", "3 coincidencias de «repintar»", "", "cli/src/ui/tui/bucle.rs:118: fn repintar(&mut self) -> Result<()>\ncli/src/ui/tui/bucle.rs:204: self.repintar()?;\ncli/src/ui/tui/worker.rs:77: self.repintar()?;", '{\n  "patron": "repintar",\n  "ruta": "cli/src/ui/tui"\n}', hace(21.3)),
    toolRica("t-3", "comando", "fallo", "salida 1 · el test de arranque no encuentra la referencia", "", "running 1 test\ntest arranque::referencia ... FAILED\n\nfailures:\n    arranque::referencia\n\ntest result: FAILED. 0 passed; 1 failed", '{\n  "comando": "cargo test -p glory-harness arranque"\n}', hace(20.8)),
    toolRica("t-4", "file_patch", "ok", "2 archivos, +18 −7", DIFF_PARCHE, "ok: 2 archivos actualizados (+18 −7)", '{\n  "ruta": "cli/src/ui/tui/worker.rs"\n}', hace(14.6)),
    toolRica("t-5", "file_write", "ok", "1 archivo, +4 −0", DIFF_ESCRITURA, "ok: cli/src/ui/tui/estado.rs escrito (4 líneas nuevas)", '{\n  "ruta": "cli/src/ui/tui/estado.rs"\n}', hace(14.3)),
    toolRica("t-6", "comando", "ok", "salida 0 · 76 tests ok", "", "running 76 tests\ntest result: ok. 76 passed; 0 failed; 0 ignored", '{\n  "comando": "cargo test -p glory-harness ui::tui"\n}', hace(13.8)),
    toolRica("t-7", "todo", "ok", "3 tareas actualizadas", "", "ListaTodo: 3 tareas (medir, aplicar, verificar)", '{\n  "items": ["medir", "aplicar", "verificar"]\n}', hace(5.5)),
  ];
}

function usosRicos(): UsoTurnoVista[] {
  return [
    { turnoEn: hace(21), provider: "opencode-go", modelo: "hy4-flash", prompt: 4820, completacion: 212 },
    { turnoEn: hace(14), provider: "opencode-go", modelo: "hy4-flash", prompt: 9130, completacion: 384 },
    { turnoEn: hace(5), provider: "opencode-go", modelo: "hy4-flash", prompt: 11240, completacion: 128 },
  ];
}

interface Sala {
  oyentes: Map<string, Set<Oyente>>;
  temporizadores: Map<string, number[]>;
  continuaciones: Map<string, () => void>;
  secuencia: number;
  /** La aprobación pendiente del fixture se emite una sola vez por carga. */
  ricoPendiente: boolean;
}

function crearSala(): Sala {
  return { oyentes: new Map(), temporizadores: new Map(), continuaciones: new Map(), secuencia: 0, ricoPendiente: true };
}

/** Guion de un turno normal: razonamiento, tools, consola, tokens, uso y cierre. */
function guionNormal(turnoId: string, texto: string): Paso[] {
  return [
    [40, { tipo: "razonamiento_delta", texto: "Reviso el workspace y el pedido. " }],
    [120, { tipo: "razonamiento", texto: "Reviso el workspace y el pedido; después edito y verifico." }],
    [200, { tipo: "tool_start", tool: "file_read", argumentos: { ruta: "core/src/nucleo/prompt.rs" } }],
    [320, { tipo: "tool_result", tool: "file_read", ok: true, resumen: "leído core/src/nucleo/prompt.rs (42 líneas)", salida: "1→pub const SYSTEM_PROMPT: &str = …;\n… 42 líneas" }],
    [420, { tipo: "token", texto: "Listo: " }],
    [470, { tipo: "token", texto: `anotado «${texto.slice(0, 48)}». ` }],
    [540, { tipo: "tool_start", tool: "file_patch", argumentos: { ruta: "core/src/nucleo/prompt.rs" } }],
    [680, { tipo: "tool_result", tool: "file_patch", ok: true, resumen: "1 archivo, +2 −1", diff: DIFF_EJEMPLO, salida: "ok: core/src/nucleo/prompt.rs actualizado (+2 −1)" }],
    [720, { tipo: "tool_start", tool: "comando", argumentos: { comando: "cargo test -p glory-harness-core prompt" } }],
    [760, { tipo: "consola_inicio", id_ejecucion: "e-mock", comando: "cargo test -p glory-harness-core prompt", conversacion_id: "mock" }],
    [800, { tipo: "consola_chunk", id_ejecucion: "e-mock", flujo: "stdout", linea: "running 12 tests" }],
    [840, { tipo: "consola_chunk", id_ejecucion: "e-mock", flujo: "stdout", linea: "test result: ok. 12 passed; 0 failed" }],
    [880, { tipo: "consola_fin", id_ejecucion: "e-mock", codigo: 0, truncada: false, duracion_ms: 140 }],
    [900, { tipo: "tool_result", tool: "comando", ok: true, resumen: "salida 0 · 12 tests ok", salida: "running 12 tests\ntest result: ok. 12 passed; 0 failed" }],
    [940, { tipo: "usage", tokens_prompt: 1840, tokens_complecion: 96, ocupacion_pct: 18.4, provider: "opencode-go", modelo: "hy4-flash" }],
    [950, { tipo: "usage_cache", tokens_cache: 1536 }],
    [1000, { tipo: "token", texto: "Verificado con los tests del módulo." }],
    [1060, { tipo: "done", turno_id: turnoId }],
  ];
}

/** Guion con error de compilación simulado (texto con «falla», «fallo» o «rompe»). */
function guionConError(turnoId: string): Paso[] {
  return [
    [80, { tipo: "tool_start", tool: "comando", argumentos: { comando: "cargo test --workspace" } }],
    [220, { tipo: "consola_inicio", id_ejecucion: "e-err", comando: "cargo test --workspace", conversacion_id: "mock" }],
    [260, { tipo: "consola_chunk", id_ejecucion: "e-err", flujo: "stderr", linea: "error[E0425]: cannot find value `estado` in this scope" }],
    [300, { tipo: "consola_fin", id_ejecucion: "e-err", codigo: 101, truncada: false, duracion_ms: 90 }],
    [340, { tipo: "tool_result", tool: "comando", ok: false, resumen: "salida 101 · error de compilación", salida: "error[E0425]: cannot find value `estado` in this scope\n--> cli/src/ui/tui/worker.rs:77:9" }],
    [420, { tipo: "error", mensaje: "el turno falló: error de compilación (simulado por el fixture)", retryable: true }],
    [480, { tipo: "done", turno_id: turnoId }],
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
    [200, { tipo: "tool_result", tool: "comando", ok: true, resumen: "salida 0, sin salida", salida: "" }],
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

/** Cierre de la aprobación sembrada del fixture (cierra la tarjeta y responde). */
function cierreRicoAprobado(): Paso[] {
  return [
    [120, { tipo: "tool_result", tool: "comando", ok: true, resumen: "salida 0 · 312 tests ok", salida: "running 312 tests\ntest result: ok. 312 passed; 0 failed" }],
    [220, { tipo: "token", texto: " Tests en verde: 312 pasan; el repintado solo ocurre bajo cambio." }],
    [300, { tipo: "usage", tokens_prompt: 12180, tokens_complecion: 148, ocupacion_pct: 22.4, provider: "opencode-go", modelo: "hy4-flash" }],
    [380, { tipo: "done", turno_id: "t-rico" }],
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
  if (pidePermiso) {
    const aprobacionId = `ap-${sala.secuencia}`;
    sala.continuaciones.set(aprobacionId, () => programarPasos(sala, sesionId, cierreAprobado(turnoId)));
    programarPasos(sala, sesionId, guionConAprobacion(aprobacionId));
    return turnoId;
  }
  if (/\b(falla|fallo|rompe)\b/i.test(texto)) {
    programarPasos(sala, sesionId, guionConError(turnoId));
    return turnoId;
  }
  programarPasos(sala, sesionId, guionNormal(turnoId, texto));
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

/** Al suscribirse a la sesión rica, emite la aprobación pendiente del fixture. */
function sembrarAprobacion(sala: Sala, sesionId: string): void {
  if (sesionId !== SESION_RICA || !sala.ricoPendiente) return;
  sala.ricoPendiente = false;
  sala.continuaciones.set(APROBACION_RICA, () => programarPasos(sala, sesionId, cierreRicoAprobado()));
  programar(sala, sesionId, 600, {
    tipo: "peticion_aprobacion",
    id: APROBACION_RICA,
    tool: "comando",
    argumentos: { comando: "cargo test --workspace", dir: "glory-harness" },
    clasificacion: "comando:*",
  });
}

function suscribir(sala: Sala, sesionId: string, alRecibir: Oyente): () => void {
  const conjunto = sala.oyentes.get(sesionId) ?? new Set<Oyente>();
  conjunto.add(alRecibir);
  sala.oyentes.set(sesionId, conjunto);
  sembrarAprobacion(sala, sesionId);
  return () => {
    conjunto.delete(alRecibir);
    if (conjunto.size === 0) sala.oyentes.delete(sesionId);
  };
}

function crearSesion(sala: Sala, proyectoId: string, titulo: string): Sesion {
  sala.secuencia += 1;
  const ahoraIso = new Date().toISOString();
  const sesion: Sesion = {
    id: `s-nueva-${sala.secuencia}`,
    proyectoId,
    titulo,
    actualizada: "ahora",
    creadaEn: ahoraIso,
    actualizadaEn: ahoraIso,
  };
  SESIONES.unshift(sesion);
  return { ...sesion };
}

function historialRico(sesion: Sesion): SesionAbierta {
  return {
    sesion: { ...sesion },
    mensajes: mensajesRicos(),
    tools: toolsRicas(),
    uso: { provider: "opencode-go", modelo: "hy4-flash", prompt: 11240, completacion: 128, llamadas: 9 },
    usosTurno: usosRicos(),
  };
}

function abrirSesion(sesionId: string): SesionAbierta {
  const sesion = SESIONES.find((s) => s.id === sesionId);
  if (sesion === undefined) throw new Error(`sesión desconocida: ${sesionId}`);
  if (sesionId === SESION_RICA) return historialRico(sesion);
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
