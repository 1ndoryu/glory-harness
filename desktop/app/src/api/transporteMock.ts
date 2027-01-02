import type { TransporteApp } from "./transporteApp";
import type {
  AccionGit,
  AccionPlan,
  AgenteEvento,
  AjustesVista,
  ComandoPersonalizado,
  ContextoVista,
  DecisionAprobacion,
  EdicionPlan,
  MensajeVista,
  ModoAgente,
  OpcionesTurno,
  ParcheAjustes,
  PlanVista,
  ProveedorModelo,
  Proyecto,
  ResultadoPlan,
  ResultadoRebobinado,
  Sesion,
  SesionAbierta,
  SeleccionModelo,
  TemaVista,
  ToolVista,
  UsoTurnoVista,
} from "./tipos";
import { PROVEEDORES_CONOCIDOS } from "./mapeo";
import { ARCHIVOS_MOCK, crearPanelMock } from "./mockPanel";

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
      id: "mr-1",
      rol: "usuario",
      texto: "Mide el arranque en frío y el repintado del bucle; dime dónde se va el tiempo.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(22),
      rebobinable: true,
    },
    {
      id: "mr-2",
      rol: "agente",
      texto:
        "Medí el arranque (4 ms frente a 9 ms de la referencia) y el bucle repinta en cada tick aunque nada cambie. Propongo dos cambios: repintar solo bajo cambio y podar el prompt de ingeniería.",
      razonamiento:
        "El pedido es rendimiento: primero mido el arranque con el binario release y después reviso el bucle de pintado en cli/src/ui/tui/bucle.rs para ver si repinta en cada tick.",
      enCurso: false,
      creadoEn: hace(21),
    },
    {
      id: "mr-3",
      rol: "usuario",
      texto: "Aplica el repintado solo bajo cambio y pásale los tests del módulo.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(15),
      rebobinable: true,
    },
    {
      id: "mr-4",
      rol: "agente",
      texto:
        "Hecho: el repintado solo ocurre cuando hay cambio. Queda verificar con los tests.\n\n| Archivo | Cambio |\n|---|---|\n| `worker.rs` | marca `sucio` en tecla, ratón y red |\n| `bucle.rs` | repinta solo si `sucio` |\n\n```rust\nif !self.sucio {\n    return Ok(());\n}\nself.terminal.draw(|f| self.dibujar(f))?;\n```\n\nVer [la guía](https://example.com/glory-harness) para más detalle; y <b>esto no es HTML</b>.\n\n- Tabla con alineación\n- Bloque de código resaltado\n\n> Cita de cierre.",
      razonamiento:
        "Toco worker.rs y bucle.rs: marco sucio en tecla, ratón, redimensionado y red; después corro los tests de la TUI.",
      enCurso: false,
      creadoEn: hace(14),
    },
    {
      id: "mr-5",
      rol: "agente",
      texto: "76/76 tests de la TUI en verde; el flake de cancelación queda anotado para V79.",
      razonamiento: "Los tests pasan salvo un flake de cancelación que ya existía; lo anoto.",
      enCurso: false,
      creadoEn: hace(13),
    },
    {
      id: "mr-6",
      rol: "usuario",
      texto: "Perfecto. Resume el estado y deja el siguiente paso apuntado.",
      razonamiento: "",
      enCurso: false,
      creadoEn: hace(6),
      rebobinable: true,
    },
    {
      id: "mr-7",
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
    toolRica("tr-1", "file_read", "ok", "leído cli/src/ui/tui/bucle.rs (312 líneas)", "", "1→//! Bucle de la TUI: entrada, pintado y despacho de eventos.\n2→pub fn ejecutar(&mut self) -> Result<()> { … }", '{\n  "ruta": "cli/src/ui/tui/bucle.rs"\n}', hace(21.6)),
    toolRica("tr-2", "file_search", "ok", "3 coincidencias de «repintar»", "", "cli/src/ui/tui/bucle.rs:118: fn repintar(&mut self) -> Result<()>\ncli/src/ui/tui/bucle.rs:204: self.repintar()?;\ncli/src/ui/tui/worker.rs:77: self.repintar()?;", '{\n  "patron": "repintar",\n  "ruta": "cli/src/ui/tui"\n}', hace(21.3)),
    toolRica("tr-3", "comando", "fallo", "salida 1 · el test de arranque no encuentra la referencia", "", "running 1 test\ntest arranque::referencia ... FAILED\n\nfailures:\n    arranque::referencia\n\ntest result: FAILED. 0 passed; 1 failed", '{\n  "comando": "cargo test -p glory-harness arranque"\n}', hace(20.8)),
    toolRica("tr-4", "file_patch", "ok", "2 archivos, +18 −7", DIFF_PARCHE, "ok: 2 archivos actualizados (+18 −7)", '{\n  "ruta": "cli/src/ui/tui/worker.rs"\n}', hace(14.6)),
    toolRica("tr-5", "file_write", "ok", "1 archivo, +4 −0", DIFF_ESCRITURA, "ok: cli/src/ui/tui/estado.rs escrito (4 líneas nuevas)", '{\n  "ruta": "cli/src/ui/tui/estado.rs"\n}', hace(14.3)),
    toolRica("tr-6", "comando", "ok", "salida 0 · 76 tests ok", "", "running 76 tests\ntest result: ok. 76 passed; 0 failed; 0 ignored", '{\n  "comando": "cargo test -p glory-harness ui::tui"\n}', hace(13.8)),
    toolRica("tr-7", "todo", "ok", "3 tareas actualizadas", "", "ListaTodo: 3 tareas (medir, aplicar, verificar)", '{\n  "items": ["medir", "aplicar", "verificar"]\n}', hace(5.5)),
  ];
}

function usosRicos(): UsoTurnoVista[] {
  return [
    { turnoEn: hace(21), provider: "opencode-go", modelo: "hy4-flash", prompt: 4820, completacion: 212 },
    { turnoEn: hace(14), provider: "opencode-go", modelo: "hy4-flash", prompt: 9130, completacion: 384 },
    { turnoEn: hace(5), provider: "opencode-go", modelo: "hy4-flash", prompt: 11240, completacion: 128 },
  ];
}

interface HistorialMock {
  mensajes: MensajeVista[];
  tools: ToolVista[];
  usosTurno: UsoTurnoVista[];
}

interface Sala {
  oyentes: Map<string, Set<Oyente>>;
  temporizadores: Map<string, number[]>;
  continuaciones: Map<string, () => void>;
  secuencia: number;
  /** La aprobación pendiente del fixture se emite una sola vez por carga. */
  ricoPendiente: boolean;
  /** [V98] Historial por sesión (rebobinar poda y persiste en memoria). */
  historial: Map<string, HistorialMock>;
  /** [V98] Propuesta de Plan Mode por sesión (mock de GET/POST /plan). */
  planes: Map<string, PlanVista>;
  /** [V99] Umbral de auto-compactación vigente (fracción 0.5..0.95). */
  pctCompactar: number;
  /** [V101] Agregado mutable del panel Ajustes (mock de GET/PATCH /ajustes). */
  ajustes: AjustesVista;
  /** [V107] Tema persistido en la "config de la sesión" (mock de GET/PATCH /config). */
  tema: string | null;
}

/** [V107] Comandos personalizados simulados (`.glory/comandos/*.md`). */
const COMANDOS_MOCK: ComandoPersonalizado[] = [
  { nombre: "revisar", descripcion: "revisa el diff contra la rama base" },
  { nombre: "resumen", descripcion: "resume la conversación en cinco viñetas" },
];

function crearSala(): Sala {
  return {
    oyentes: new Map(),
    temporizadores: new Map(),
    continuaciones: new Map(),
    secuencia: 0,
    ricoPendiente: true,
    historial: new Map(),
    planes: new Map(),
    pctCompactar: 0.8,
    ajustes: ajustesMock(),
    tema: null,
  };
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
    [945, { tipo: "contexto_detalle", max_ventana: 150000, reserva_salida: 20000, system_instrucciones: 1180, definiciones_tools: 4620, mensajes: 17480, resultados_tools: 640, total_entrada: 23920, ocupacion_pct: 18.4 }],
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

/** [V98] Guion de un turno en modo plan: propone y no toca archivos. */
function guionPlan(turnoId: string): Paso[] {
  return [
    [60, { tipo: "razonamiento", texto: "Preparo la propuesta sin tocar archivos (modo plan)." }],
    [160, { tipo: "token", texto: "He preparado una propuesta de plan con 2 cambios para que la revises." }],
    [260, { tipo: "plan_propuesto", cambios: 2, resumen: "2 cambios propuestos (mock)" }],
    [320, { tipo: "done", turno_id: turnoId }],
  ];
}

/** [V98] Propuesta de ejemplo del mock (edición + archivo nuevo). */
function planMock(): PlanVista {
  return {
    aplicado: false,
    resumen: "PROPUESTA EN MODO PLAN (2 cambio(s), aún NO aplicados):",
    cambios: [
      {
        ruta: "desktop/app/src/ejemplo.ts",
        diff: "@@ -1,1 +1,2 @@\n-export const version = 1;\n+export const version = 2;\n+export const plan = true;",
        antes: "export const version = 1;\n",
        despues: "export const version = 2;\nexport const plan = true;\n",
      },
      {
        ruta: "docs/plan-ejemplo.md",
        diff: "@@ -0,0 +1,4 @@\n+# Plan de ejemplo\n+\n+- Revisar la propuesta\n+- Aplicar los cambios",
        antes: "",
        despues: "# Plan de ejemplo\n\n- Revisar la propuesta\n- Aplicar los cambios\n",
      },
    ],
  };
}

function diffSimple(antes: string, despues: string): string {
  const viejas = antes.length > 0 ? antes.replace(/\n$/, "").split("\n") : [];
  const nuevas = despues.length > 0 ? despues.replace(/\n$/, "").split("\n") : [];
  const lineas = [`@@ -1,${viejas.length} +1,${nuevas.length} @@`];
  for (const l of viejas) lineas.push(`-${l}`);
  for (const l of nuevas) lineas.push(`+${l}`);
  return lineas.join("\n");
}

function enviarTurno(sala: Sala, sesionId: string, texto: string, opciones: OpcionesTurno): string {
  sala.secuencia += 1;
  const turnoId = `t-${sala.secuencia}`;
  if (opciones.modo === "plan" || /\bplan\b/i.test(texto)) {
    sala.planes.set(sesionId, planMock());
    programarPasos(sala, sesionId, guionPlan(turnoId));
    return turnoId;
  }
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

function responderAprobacion(
  sala: Sala,
  sesionId: string,
  aprobacionId: string,
  decision: DecisionAprobacion,
  _nota?: string,
): void {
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

/** [V98] Historial en memoria de la sesión (se siembra al abrir la rica). */
function historialDe(sala: Sala, sesion: Sesion): HistorialMock {
  const guardado = sala.historial.get(sesion.id);
  if (guardado !== undefined) return guardado;
  const inicial: HistorialMock =
    sesion.id === SESION_RICA
      ? { mensajes: mensajesRicos(), tools: toolsRicas(), usosTurno: usosRicos() }
      : { mensajes: [], tools: [], usosTurno: [] };
  sala.historial.set(sesion.id, inicial);
  return inicial;
}

function abrirSesion(sala: Sala, sesionId: string): SesionAbierta {
  const sesion = SESIONES.find((s) => s.id === sesionId);
  if (sesion === undefined) throw new Error(`sesión desconocida: ${sesionId}`);
  const h = historialDe(sala, sesion);
  const uso =
    sesionId === SESION_RICA
      ? { provider: "opencode-go", modelo: "hy4-flash", prompt: 11240, completacion: 128, llamadas: 9 }
      : { provider: null, modelo: null, prompt: 0, completacion: 0, llamadas: 0 };
  return {
    sesion: { ...sesion },
    mensajes: h.mensajes.map((m) => ({ ...m })),
    tools: h.tools.map((t) => ({ ...t })),
    uso,
    usosTurno: h.usosTurno.map((u) => ({ ...u })),
  };
}

function copiarPlan(plan: PlanVista): PlanVista {
  return { ...plan, cambios: plan.cambios.map((c) => ({ ...c })) };
}

function obtenerPlanMock(sala: Sala, sesionId: string): PlanVista | null {
  const plan = sala.planes.get(sesionId);
  return plan === undefined ? null : copiarPlan(plan);
}

function accionPlanMock(sala: Sala, sesionId: string, accion: AccionPlan): ResultadoPlan | null {
  const actual = sala.planes.get(sesionId);
  if (actual === undefined) return null;
  let plan: PlanVista;
  let resultado: string;
  if (accion === "aplicar") {
    plan = { ...actual, aplicado: true };
    resultado = `Propuesta aplicada (${actual.cambios.length} cambio(s))`;
  } else if (accion === "deshacer") {
    plan = { ...actual, aplicado: false };
    resultado = "Checkpoint restaurado: archivos como estaban antes del plan";
  } else {
    plan = { ...actual, cambios: [], aplicado: false, resumen: "" };
    resultado = `Propuesta descartada (${actual.cambios.length} cambio(s) sin aplicar).`;
  }
  sala.planes.set(sesionId, plan);
  return { plan: copiarPlan(plan), resultado };
}

function editarPlanMock(sala: Sala, sesionId: string, edicion: EdicionPlan): ResultadoPlan | null {
  const actual = sala.planes.get(sesionId);
  if (actual === undefined) return null;
  const cambios = actual.cambios.map((c) =>
    c.ruta === edicion.ruta
      ? { ...c, despues: edicion.contenido, diff: diffSimple(c.antes, edicion.contenido) }
      : c,
  );
  const plan = { ...actual, cambios };
  sala.planes.set(sesionId, plan);
  return { plan: copiarPlan(plan), resultado: `Cambio editado: ${edicion.ruta}` };
}

function rutaDeArgumentos(argumentos: string): string {
  try {
    const j = JSON.parse(argumentos) as { ruta?: unknown };
    return typeof j.ruta === "string" ? j.ruta : "";
  } catch {
    return "";
  }
}

function rebobinarMock(
  sala: Sala,
  sesionId: string,
  mensajeId: string,
  editar: boolean,
): ResultadoRebobinado {
  const sesion = SESIONES.find((s) => s.id === sesionId);
  if (sesion === undefined) throw new Error(`sesión desconocida: ${sesionId}`);
  const h = historialDe(sala, sesion);
  const indice = h.mensajes.findIndex((m) => m.id === mensajeId);
  const objetivo = indice >= 0 ? h.mensajes[indice] : undefined;
  if (objetivo === undefined || objetivo.rol !== "usuario") {
    throw new Error("mensaje objetivo no encontrado o no es de usuario");
  }
  const corte = editar ? indice : indice + 1;
  const mensajes = h.mensajes.slice(0, corte);
  const creado = objetivo.creadoEn ?? "";
  const delTramo = h.tools.filter(
    (t) =>
      t.turnoEn !== undefined &&
      t.turnoEn > creado &&
      (t.tool === "file_write" || t.tool === "file_patch"),
  );
  const archivosTramo = editar
    ? []
    : [...new Set(delTramo.map((t) => rutaDeArgumentos(t.argumentos)).filter((r) => r.length > 0))];
  const tools = h.tools.filter((t) => t.turnoEn === undefined || t.turnoEn <= creado);
  const usosTurno = h.usosTurno.filter((u) => u.turnoEn <= creado);
  sala.historial.set(sesionId, { mensajes, tools, usosTurno });
  return { sesion: abrirSesion(sala, sesionId), archivosTramo };
}

/** [V99] Desglose de contexto simulado (GET /contexto). */
function contextoMock(sala: Sala): ContextoVista {
  const max = 150000;
  const reserva = 20000;
  const system = 1180;
  const tools = 4620;
  const mensajes = 17480;
  const resultados = 640;
  const total = system + tools + mensajes + resultados;
  const pct = sala.pctCompactar;
  return {
    max_ventana: max,
    reserva_salida: reserva,
    system_instrucciones: system,
    definiciones_tools: tools,
    mensajes,
    resultados_tools: resultados,
    total_entrada: total,
    ocupacion_pct: Math.round((total / (max - reserva)) * 1000) / 10,
    umbral_pct: Math.round(Math.max(0.75, pct) * 1000) / 10,
    pct_compactar: pct,
  };
}

/** [V101] Agregado de Ajustes simulado (GET /ajustes). */
function ajustesMock(): AjustesVista {
  return {
    workspace: "~/area-trabajo/glory-harness",
    sentinela: {
      habilitada: false,
      bloquear_comandos: true,
      analizar_escrituras: true,
      pre_done: false,
      max_tokens: 140,
      bloquear_git_destructivo: true,
      bloquear_borrado_raiz: true,
      bloquear_pipas_shell: true,
      reglas: [
        { binario: "ssh", motivo: "el taller se usa por sentinela", sugerencia: "sentinela cargo" },
        { binario: "scp", motivo: "el taller se usa por sentinela", sugerencia: "sentinela leer" },
      ],
    },
    sentinela_origen: "glory-harness.toml",
    permisos: [
      { categoria: "comando:seguro", patron: "**", accion: "allow" },
      { categoria: "archivo:lectura", patron: "docs/**", accion: "allow" },
    ],
    hooks: { pre_compact: { comando: "scripts/pre-compactar.sh", args: ["--breve"], timeout_ms: 5000 } },
    mcp: [
      { nombre: "docs", comando: "npx", argumentos: ["-y", "@modelcontextprotocol/server-filesystem", "."] },
    ],
    mcp_error: null,
    memorias: {
      ambito: "proyecto",
      total: 2,
      entradas: [
        { clave: "build-colab", contenido: "El build de la app corre en colab con npm --prefix desktop/app run build.", usos: 4 },
        { clave: "sello-completo", contenido: "close exige clippy, suite completa y análisis; firmar con check --solo-nuevo.", usos: 2 },
      ],
    },
    meta: { texto: null },
  };
}

/** Copia profunda para que la UI no mute el estado interno del mock. */
function clonarAjustes(ajustes: AjustesVista): AjustesVista {
  return JSON.parse(JSON.stringify(ajustes)) as AjustesVista;
}

export function crearTransporteMock(): TransporteApp {
  const sala = crearSala();
  const panel = crearPanelMock({
    emitir: (sesionId, evento) => emitir(sala, sesionId, evento),
    programar: (sesionId, retraso, evento) => programar(sala, sesionId, retraso, evento),
  });
  let proyectoActivo = "p-gh";
  return {
    nombre: "mock",
    listarProyectos: async () => PROYECTOS.map((p) => ({ ...p })),
    listarSesiones: async (proyectoId: string) => {
      proyectoActivo = proyectoId;
      return SESIONES.filter((s) => s.proyectoId === proyectoId).map((s) => ({ ...s }));
    },
    crearSesion: async (proyectoId: string, titulo = "Nueva sesión") => crearSesion(sala, proyectoId, titulo),
    abrirSesion: async (sesionId: string) => abrirSesion(sala, sesionId),
    ramaActiva: async () => PROYECTOS.find((p) => p.id === proyectoActivo)?.rama ?? "",
    enviarTurno: async (sesionId: string, texto: string, opciones: OpcionesTurno) =>
      enviarTurno(sala, sesionId, texto, opciones),
    cancelarTurno: async (sesionId: string, _turnoId: string) => {
      limpiar(sala, sesionId);
      emitir(sala, sesionId, { tipo: "error", mensaje: "turno interrumpido por el usuario", retryable: true });
    },
    responderAprobacion: async (
      sesionId: string,
      aprobacionId: string,
      decision: DecisionAprobacion,
      nota?: string,
    ) => {
      responderAprobacion(sala, sesionId, aprobacionId, decision, nota);
    },
    obtenerPlan: async (sesionId: string) => obtenerPlanMock(sala, sesionId),
    accionPlan: async (sesionId: string, accion: AccionPlan) => accionPlanMock(sala, sesionId, accion),
    editarPlan: async (sesionId: string, edicion: EdicionPlan) =>
      editarPlanMock(sala, sesionId, edicion),
    rebobinar: async (sesionId: string, mensajeId: string, editar: boolean) =>
      rebobinarMock(sala, sesionId, mensajeId, editar),
    restaurarArchivos: async (_sesionId: string) => "Archivos restaurados (mock)",
    suscribirEventos: (sesionId: string, alRecibir: Oyente) => suscribir(sala, sesionId, alRecibir),
    cambiarModo: async (_sesionId: string, _modo: ModoAgente) => undefined,
    listarProveedores: async (_sesionId: string) =>
      PROVEEDORES_MOCK.map((p) => ({ ...p, modelos: [...p.modelos] })),
    cambiarModelo: async (_sesionId: string, _seleccion: SeleccionModelo) => undefined,
    compactar: async (_sesionId: string) =>
      "contexto compactado: 1840 → 620 tokens (ahorro 66%) · ctx 12%",
    obtenerContexto: async (_sesionId: string) => contextoMock(sala),
    cambiarPctCompactar: async (_sesionId: string, pct: number) => {
      sala.pctCompactar = pct;
    },
    listarComandos: async (_sesionId: string) => COMANDOS_MOCK.map((c) => ({ ...c })),
    obtenerTema: async (_sesionId: string) => sala.tema,
    cambiarTema: async (_sesionId: string, tema: TemaVista) => {
      sala.tema = tema;
    },
    obtenerAjustes: async (_sesionId: string) => clonarAjustes(sala.ajustes),
    cambiarAjustes: async (_sesionId: string, parche: ParcheAjustes) => {
      if (parche.sentinela_habilitada !== undefined) {
        sala.ajustes.sentinela.habilitada = parche.sentinela_habilitada;
        sala.ajustes.sentinela_origen = "panel";
      }
      if (parche.quitar_permiso !== undefined) {
        const q = parche.quitar_permiso;
        sala.ajustes.permisos = sala.ajustes.permisos.filter(
          (r) => !(r.categoria === q.categoria && r.patron === q.patron),
        );
      }
      return clonarAjustes(sala.ajustes);
    },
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
    reposGit: async () => panel.reposGit(),
    estadoGit: async (_sesionId: string, ruta?: string) => panel.estadoGit(ruta ?? ""),
    accionGit: async (_sesionId: string, accion: AccionGit, rutas: string[], ruta?: string) =>
      panel.accionGit(_sesionId, accion, rutas, ruta ?? ""),
    listarArchivos: async (_sesionId: string, ruta: string) => panel.listarArchivos(ruta),
    leerArchivo: async (_sesionId: string, ruta: string) => panel.leerArchivo(ruta),
    listarConsolas: async () => panel.listarConsolas(),
    crearConsola: async (sesionId: string, comando?: string) => panel.crearConsola(sesionId, comando),
    salidaConsola: async (sesionId: string, idEjecucion: string) =>
      panel.salidaConsola(sesionId, idEjecucion),
    escribirConsola: async (sesionId: string, idEjecucion: string, texto: string) => {
      panel.escribirConsola(sesionId, idEjecucion, texto);
    },
    matarConsola: async (sesionId: string, idEjecucion: string) => {
      panel.matarConsola(sesionId, idEjecucion);
    },
    cerrar: () => {
      for (const sesionId of [...sala.temporizadores.keys()]) limpiar(sala, sesionId);
      sala.oyentes.clear();
      sala.continuaciones.clear();
    },
  };
}
