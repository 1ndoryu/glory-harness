import type { TransporteApp } from "./transporteApp";
import type {
  AccionGit,
  AccionPlan,
  AgenteEvento,
  AjustesVista,
  ArchivoLeido,
  ComandoPersonalizado,
  ConsolaVista,
  ContextoVista,
  DecisionAprobacion,
  EdicionPlan,
  EstadoGitVista,
  LineaConsolaVista,
  ListadoArchivos,
  ModoAgente,
  OpcionesTurno,
  ParcheAjustes,
  PlanVista,
  ProveedorModelo,
  Proyecto,
  RepoGitVista,
  ResultadoBusqueda,
  ResultadoPlan,
  ResultadoRebobinado,
  Sesion,
  SesionAbierta,
  SeleccionModelo,
  TemaVista,
} from "./tipos";
import {
  aHistorial,
  aPlanVista,
  aProveedoresWeb,
  aResumenUso,
  aProyecto,
  aResultadoPlan,
  aSesion,
  cuerpoAprobacionHttp,
  mensajeDe,
  textoCompactacion,
  type CargaConversacionCruda,
  type ConversacionCruda,
  type PlanCrudo,
  type ProveedorWebCrudo,
  type ResumenCompactacion,
  type WorkspaceCrudo,
} from "./mapeo";

/**
 * Adaptador REST + SSE contra `glory-harness web` (`cli/src/comandos/web/`)
 * para controlar desde el móvil/PWA los agentes que corren en PC o VPS
 * (24CA-1 F1).
 *
 * Sesión web: `GET /api/v1/session/actual` reanuda la de la cookie
 * `gh_sesion`; si no existe, `POST /api/v1/session` crea una. El servidor
 * sirve la app en el mismo origen (o `vite` proxya `/api`), así que la cookie
 * `HttpOnly` viaja sola en `fetch` y en `EventSource`.
 */

interface EstadoHttp {
  base: string;
  sesion: string | null;
  proyectos: Map<string, Proyecto>;
  activaId: string | null;
  sesiones: Map<string, Sesion>;
  /** Último modo aplicado con `PATCH /config`; `null` = desconocido. */
  modo: ModoAgente | null;
  errorVisto: boolean;
  fuentes: Set<EventSource>;
}

interface RespuestaApi {
  ok?: boolean;
  code?: string;
  message?: string;
}

function normalizarBase(servidor: string): string {
  return servidor.trim().replace(/\/+$/, "");
}

/** Tope por petición REST (los turnos corren en segundo plano en el servidor). */
const TIEMPO_ESPERA_MS = 15_000;

async function pedir<T extends RespuestaApi>(
  estado: EstadoHttp,
  metodo: string,
  ruta: string,
  cuerpo?: unknown,
): Promise<T> {
  const opciones: RequestInit = { method: metodo, credentials: "include" };
  if (cuerpo !== undefined) {
    opciones.headers = { "Content-Type": "application/json" };
    opciones.body = JSON.stringify(cuerpo);
  }
  const respuesta = await fetch(`${estado.base}${ruta}`, {
    ...opciones,
    signal: AbortSignal.timeout(TIEMPO_ESPERA_MS),
  });
  const texto = await respuesta.text();
  let datos: T;
  try {
    datos = JSON.parse(texto) as T;
  } catch {
    throw new Error(`respuesta no JSON del servidor (${respuesta.status})`);
  }
  if (!respuesta.ok || datos.ok === false) {
    throw new Error(datos.message ?? `error del servidor (${respuesta.status})`);
  }
  return datos;
}

async function asegurarSesion(estado: EstadoHttp): Promise<string> {
  if (estado.sesion !== null) return estado.sesion;
  try {
    const actual = await pedir<RespuestaApi & { session_id: string }>(
      estado,
      "GET",
      "/api/v1/session/actual",
    );
    estado.sesion = actual.session_id;
  } catch {
    const nueva = await pedir<RespuestaApi & { session_id: string }>(estado, "POST", "/api/v1/session");
    estado.sesion = nueva.session_id;
  }
  return estado.sesion;
}

async function pedirSesion<T extends RespuestaApi>(
  estado: EstadoHttp,
  metodo: string,
  ruta: string,
  cuerpo?: unknown,
): Promise<T> {
  const sesion = await asegurarSesion(estado);
  return pedir<T>(estado, metodo, `/api/v1/session/${sesion}${ruta}`, cuerpo);
}

async function listarProyectosH(estado: EstadoHttp): Promise<Proyecto[]> {
  const r = await pedirSesion<RespuestaApi & { workspaces: WorkspaceCrudo[]; activa: WorkspaceCrudo | null }>(
    estado,
    "GET",
    "/workspaces",
  );
  estado.proyectos = new Map(r.workspaces.map((w) => [w.id, aProyecto(w)]));
  estado.activaId = r.activa?.id ?? null;
  return [...estado.proyectos.values()];
}

/** La sesión web tiene UN área activa: cambiarla antes de listar/crear/turnear. */
async function asegurarProyectoH(estado: EstadoHttp, proyectoId: string): Promise<void> {
  if (estado.activaId === proyectoId) return;
  if (!estado.proyectos.has(proyectoId)) await listarProyectosH(estado);
  const proyecto = estado.proyectos.get(proyectoId);
  if (proyecto === undefined) throw new Error(`proyecto desconocido: ${proyectoId}`);
  await pedirSesion(estado, "POST", "/workspace", { ruta: proyecto.ruta });
  estado.activaId = proyectoId;
  estado.modo = null;
}

async function listarSesionesH(estado: EstadoHttp, proyectoId: string): Promise<Sesion[]> {
  await asegurarProyectoH(estado, proyectoId);
  const r = await pedirSesion<RespuestaApi & { conversaciones: ConversacionCruda[] }>(
    estado,
    "GET",
    "/conversations",
  );
  const lista = r.conversaciones
    .filter((c) => c.archivada !== true)
    .map((c) => aSesion(c, proyectoId));
  for (const sesion of lista) estado.sesiones.set(sesion.id, sesion);
  return lista;
}

async function crearSesionH(estado: EstadoHttp, proyectoId: string, titulo: string): Promise<Sesion> {
  await asegurarProyectoH(estado, proyectoId);
  const r = await pedirSesion<RespuestaApi & { conversacion: ConversacionCruda }>(
    estado,
    "POST",
    "/conversations",
    { titulo },
  );
  const sesion = aSesion(r.conversacion, proyectoId);
  estado.sesiones.set(sesion.id, sesion);
  return sesion;
}

async function abrirSesionH(estado: EstadoHttp, sesionId: string): Promise<SesionAbierta> {
  const r = await pedirSesion<RespuestaApi & CargaConversacionCruda>(
    estado,
    "GET",
    `/conversations/${encodeURIComponent(sesionId)}/messages`,
  );
  const cache = estado.sesiones.get(sesionId);
  const sesion: Sesion =
    cache !== undefined
      ? { ...cache, titulo: r.titulo }
      : { id: r.id, proyectoId: estado.activaId ?? "", titulo: r.titulo, actualizada: "" };
  return { sesion, ...aHistorial(r), uso: aResumenUso(r) };
}

/** Rama del área activa (`GET /git/estado`); vacío si no es repo o falla. */
async function ramaActivaH(estado: EstadoHttp): Promise<string> {
  try {
    const r = await pedirSesion<RespuestaApi & { rama?: string | null }>(estado, "GET", "/git/estado");
    return r.rama ?? "";
  } catch {
    // Git es opcional en la app: sin repo la rama simplemente no se pinta.
    return "";
  }
}

async function aplicarModoH(estado: EstadoHttp, modo: ModoAgente): Promise<void> {
  await pedirSesion(estado, "PATCH", "/config", { modo });
  estado.modo = modo;
}

async function listarProveedoresH(estado: EstadoHttp): Promise<ProveedorModelo[]> {
  const r = await pedirSesion<RespuestaApi & { proveedores: ProveedorWebCrudo[] }>(
    estado,
    "GET",
    "/providers",
  );
  return aProveedoresWeb(r.proveedores);
}

function cuerpoModelo(seleccion: SeleccionModelo): Record<string, string> {
  const cuerpo: Record<string, string> = {};
  if (seleccion.provider !== null) cuerpo.provider = seleccion.provider;
  if (seleccion.modelo !== null) cuerpo.modelo = seleccion.modelo;
  if (seleccion.razonamiento !== null) cuerpo.razonamiento = seleccion.razonamiento;
  return cuerpo;
}

async function cambiarModeloH(estado: EstadoHttp, seleccion: SeleccionModelo): Promise<void> {
  const cuerpo = cuerpoModelo(seleccion);
  if (Object.keys(cuerpo).length === 0) return;
  await pedirSesion(estado, "PATCH", "/config", cuerpo);
}

async function compactarH(estado: EstadoHttp, sesionId: string): Promise<string> {
  const r = await pedirSesion<RespuestaApi & ResumenCompactacion>(estado, "POST", "/compactar", {
    conversacion_id: sesionId,
    instruccion: null,
  });
  return textoCompactacion(r);
}

async function obtenerContextoH(estado: EstadoHttp, sesionId: string): Promise<ContextoVista | null> {
  const ruta = "/contexto?conversacion_id=" + encodeURIComponent(sesionId);
  const r = await pedirSesion<RespuestaApi & ContextoVista>(estado, "GET", ruta);
  return {
    max_ventana: r.max_ventana,
    reserva_salida: r.reserva_salida,
    system_instrucciones: r.system_instrucciones,
    definiciones_tools: r.definiciones_tools,
    mensajes: r.mensajes,
    resultados_tools: r.resultados_tools,
    total_entrada: r.total_entrada,
    ocupacion_pct: r.ocupacion_pct,
    umbral_pct: r.umbral_pct ?? null,
    pct_compactar: r.pct_compactar ?? null,
  };
}

async function cambiarPctCompactarH(estado: EstadoHttp, pct: number): Promise<void> {
  await pedirSesion(estado, "PATCH", "/config", { pct_compactar: pct });
}

/** [V107] Comandos personalizados del workspace (`GET /comandos`). */
async function listarComandosH(estado: EstadoHttp): Promise<ComandoPersonalizado[]> {
  const r = await pedirSesion<RespuestaApi & { comandos?: ComandoPersonalizado[] }>(
    estado,
    "GET",
    "/comandos",
  );
  return (r.comandos ?? []).map((c) => ({ nombre: c.nombre, descripcion: c.descripcion }));
}

/** [V107] Tema guardado en la sesión (`GET /config`); el store lo valida. */
async function obtenerTemaH(estado: EstadoHttp): Promise<string | null> {
  const r = await pedirSesion<RespuestaApi & { config?: { tema?: string | null } }>(
    estado,
    "GET",
    "/config",
  );
  return typeof r.config?.tema === "string" ? r.config.tema : null;
}

/** [V107] Persiste el tema en la config de la sesión (`PATCH /config`). */
async function cambiarTemaH(estado: EstadoHttp, tema: TemaVista): Promise<void> {
  await pedirSesion(estado, "PATCH", "/config", { tema });
}

async function obtenerAjustesH(estado: EstadoHttp): Promise<AjustesVista | null> {
  const r = await pedirSesion<RespuestaApi & { ajustes: AjustesVista }>(estado, "GET", "/ajustes");
  return r.ajustes ?? null;
}

async function cambiarAjustesH(estado: EstadoHttp, parche: ParcheAjustes): Promise<AjustesVista | null> {
  const r = await pedirSesion<RespuestaApi & { ajustes: AjustesVista }>(estado, "PATCH", "/ajustes", parche);
  return r.ajustes ?? null;
}

async function buscarArchivosH(estado: EstadoHttp, consulta: string): Promise<ResultadoBusqueda> {
  const ruta = "/files/buscar?consulta=" + encodeURIComponent(consulta);
  return pedirSesion<RespuestaApi & ResultadoBusqueda>(estado, "GET", ruta);
}

function consultaRuta(ruta?: string): string {
  return ruta === undefined || ruta.length === 0 ? "" : "?ruta=" + encodeURIComponent(ruta);
}

async function reposGitH(estado: EstadoHttp): Promise<RepoGitVista[]> {
  const r = await pedirSesion<RespuestaApi & { repos: RepoGitVista[] }>(estado, "GET", "/git/repos");
  return r.repos ?? [];
}

async function estadoGitH(estado: EstadoHttp, ruta?: string): Promise<EstadoGitVista | null> {
  const r = await pedirSesion<RespuestaApi & EstadoGitVista>(
    estado,
    "GET",
    "/git/estado" + consultaRuta(ruta),
  );
  return r;
}

async function accionGitH(
  estado: EstadoHttp,
  accion: AccionGit,
  rutas: string[],
  ruta?: string,
): Promise<EstadoGitVista | null> {
  const r = await pedirSesion<RespuestaApi & { estado: EstadoGitVista }>(estado, "POST", "/git/accion", {
    accion,
    rutas,
    ruta: ruta ?? null,
  });
  return r.estado ?? null;
}

async function listarArchivosH(estado: EstadoHttp, ruta: string): Promise<ListadoArchivos> {
  const q = "?ruta=" + encodeURIComponent(ruta) + "&profundidad=0";
  return pedirSesion<RespuestaApi & ListadoArchivos>(estado, "GET", "/files/listar" + q);
}

async function leerArchivoH(estado: EstadoHttp, ruta: string): Promise<ArchivoLeido> {
  return pedirSesion<RespuestaApi & ArchivoLeido>(
    estado,
    "GET",
    "/files/leer?ruta=" + encodeURIComponent(ruta),
  );
}

interface ConsolaCrudaHttp {
  id_ejecucion: string;
  comando: string;
  viva: boolean;
  codigo_salida: number | null;
  origen?: string;
  lineas?: LineaConsolaVista[];
}

function aConsolaHttp(cruda: ConsolaCrudaHttp): ConsolaVista {
  return {
    id: cruda.id_ejecucion,
    comando: cruda.comando,
    viva: cruda.viva,
    codigo: cruda.codigo_salida ?? null,
    origen: cruda.origen === "usuario" ? "usuario" : "agente",
    lineas: (cruda.lineas ?? []).map((l) => ({ flujo: l.flujo === "stderr" ? "stderr" : "stdout", linea: l.linea })),
  };
}

async function listarConsolasH(estado: EstadoHttp): Promise<ConsolaVista[]> {
  const r = await pedirSesion<RespuestaApi & { consolas: ConsolaCrudaHttp[] }>(estado, "GET", "/consolas");
  return (r.consolas ?? []).map((c) => aConsolaHttp({ ...c, lineas: [] }));
}

async function crearConsolaH(estado: EstadoHttp, comando?: string): Promise<ConsolaVista> {
  const r = await pedirSesion<RespuestaApi & ConsolaCrudaHttp>(
    estado,
    "POST",
    "/consolas",
    comando === undefined ? {} : { comando },
  );
  return aConsolaHttp({ ...r, viva: true, codigo_salida: null, lineas: [] });
}

async function salidaConsolaH(estado: EstadoHttp, idEjecucion: string): Promise<ConsolaVista> {
  const r = await pedirSesion<RespuestaApi & ConsolaCrudaHttp>(
    estado,
    "GET",
    `/consolas/${encodeURIComponent(idEjecucion)}/salida`,
  );
  return aConsolaHttp(r);
}

async function escribirConsolaH(estado: EstadoHttp, idEjecucion: string, texto: string): Promise<void> {
  await pedirSesion(estado, "POST", `/consolas/${encodeURIComponent(idEjecucion)}/escribir`, { texto });
}

async function matarConsolaH(estado: EstadoHttp, idEjecucion: string): Promise<void> {
  await pedirSesion(estado, "POST", `/consolas/${encodeURIComponent(idEjecucion)}/matar`);
}

async function enviarTurnoH(
  estado: EstadoHttp,
  sesionId: string,
  texto: string,
  opciones: OpcionesTurno,
): Promise<string> {
  if (estado.modo !== opciones.modo) await aplicarModoH(estado, opciones.modo);
  estado.errorVisto = false;
  const r = await pedirSesion<RespuestaApi & { turn_id: string }>(estado, "POST", "/turns", {
    message: texto,
    conversacion_id: sesionId,
  });
  return r.turn_id;
}

async function cancelarTurnoH(estado: EstadoHttp, turnoId: string): Promise<void> {
  await pedirSesion(estado, "POST", `/turns/${encodeURIComponent(turnoId)}/cancel`);
}

async function responderAprobacionH(
  estado: EstadoHttp,
  aprobacionId: string,
  decision: DecisionAprobacion,
  nota?: string,
): Promise<void> {
  await pedirSesion(
    estado,
    "POST",
    `/approvals/${encodeURIComponent(aprobacionId)}`,
    cuerpoAprobacionHttp(decision, nota),
  );
}

/** [V98] Propuesta de Plan Mode vigente (`GET /plan`); `null` si está vacía. */
async function obtenerPlanH(estado: EstadoHttp): Promise<PlanVista | null> {
  const r = await pedirSesion<RespuestaApi & PlanCrudo>(estado, "GET", "/plan");
  const plan = aPlanVista(r);
  return plan.cambios.length > 0 ? plan : null;
}

async function accionPlanH(estado: EstadoHttp, accion: AccionPlan): Promise<ResultadoPlan | null> {
  const r = await pedirSesion<RespuestaApi & PlanCrudo>(estado, "POST", "/plan", { accion });
  return aResultadoPlan(r);
}

async function editarPlanH(estado: EstadoHttp, edicion: EdicionPlan): Promise<ResultadoPlan | null> {
  const r = await pedirSesion<RespuestaApi & PlanCrudo>(estado, "POST", "/plan", {
    accion: "editar",
    ruta: edicion.ruta,
    contenido: edicion.contenido,
  });
  return aResultadoPlan(r);
}

/** [V98] Rebobinar hasta un mensaje de usuario y reconciliar el historial. */
async function rebobinarH(
  estado: EstadoHttp,
  sesionId: string,
  mensajeId: string,
  editar: boolean,
): Promise<ResultadoRebobinado> {
  const r = await pedirSesion<RespuestaApi & CargaConversacionCruda>(
    estado,
    "POST",
    `/conversations/${encodeURIComponent(sesionId)}/rewind`,
    { hasta_mensaje_id: mensajeId, editar },
  );
  const cache = estado.sesiones.get(sesionId);
  const sesion: Sesion =
    cache !== undefined
      ? { ...cache, titulo: r.titulo }
      : { id: r.id, proyectoId: estado.activaId ?? "", titulo: r.titulo, actualizada: "" };
  return {
    sesion: { sesion, ...aHistorial(r), uso: aResumenUso(r) },
    archivosTramo: r.archivos_tramo ?? [],
  };
}

/** [V98] El servidor web no tiene vault de archivos: no hay nada que restaurar. */
async function restaurarArchivosH(): Promise<string> {
  throw new Error("restaurar archivos solo está disponible en el escritorio Tauri");
}

function leerEvento(ev: Event): MessageEvent<string> {
  return ev as MessageEvent<string>;
}

function suscribirEventosH(
  estado: EstadoHttp,
  _sesionId: string,
  alRecibir: (evento: AgenteEvento) => void,
): () => void {
  let fuente: EventSource | null = null;
  let cancelado = false;
  const enganchar = (es: EventSource): void => {
    es.addEventListener("agent.event", (ev) => {
      const evento = JSON.parse(leerEvento(ev).data) as AgenteEvento;
      if (evento.tipo === "error") estado.errorVisto = true;
      alRecibir(evento);
    });
    es.addEventListener("turn.finished", (ev) => {
      const datos = JSON.parse(leerEvento(ev).data) as { ok: boolean; error?: string | null };
      const error = datos.error ?? "";
      if (!datos.ok && error.length > 0 && !estado.errorVisto) {
        alRecibir({ tipo: "error", mensaje: error, retryable: true });
      }
    });
  };
  const abrir = async (): Promise<void> => {
    const sesion = await asegurarSesion(estado);
    if (cancelado) return;
    const es = new EventSource(`${estado.base}/api/v1/session/${sesion}/events`, {
      withCredentials: true,
    });
    fuente = es;
    estado.fuentes.add(es);
    enganchar(es);
  };
  void abrir().catch((error: unknown) => {
    if (!cancelado) alRecibir({ tipo: "error", mensaje: mensajeDe(error), retryable: true });
  });
  return () => {
    cancelado = true;
    if (fuente !== null) {
      estado.fuentes.delete(fuente);
      fuente.close();
      fuente = null;
    }
  };
}

function cerrarH(estado: EstadoHttp): void {
  for (const fuente of estado.fuentes) fuente.close();
  estado.fuentes.clear();
}

export function crearTransporteHttpSse(servidor: string): TransporteApp {
  const estado: EstadoHttp = {
    base: normalizarBase(servidor),
    sesion: null,
    proyectos: new Map(),
    activaId: null,
    sesiones: new Map(),
    modo: null,
    errorVisto: false,
    fuentes: new Set(),
  };
  return {
    nombre: "http-sse",
    listarProyectos: () => listarProyectosH(estado),
    listarSesiones: (proyectoId) => listarSesionesH(estado, proyectoId),
    crearSesion: (proyectoId, titulo = "Nueva sesión") => crearSesionH(estado, proyectoId, titulo),
    abrirSesion: (sesionId) => abrirSesionH(estado, sesionId),
    ramaActiva: () => ramaActivaH(estado),
    enviarTurno: (sesionId, texto, opciones) => enviarTurnoH(estado, sesionId, texto, opciones),
    cancelarTurno: (_sesionId, turnoId) => cancelarTurnoH(estado, turnoId),
    responderAprobacion: (_sesionId, aprobacionId, decision, nota) =>
      responderAprobacionH(estado, aprobacionId, decision, nota),
    obtenerPlan: () => obtenerPlanH(estado),
    accionPlan: (_sesionId, accion) => accionPlanH(estado, accion),
    editarPlan: (_sesionId, edicion) => editarPlanH(estado, edicion),
    rebobinar: (sesionId, mensajeId, editar) => rebobinarH(estado, sesionId, mensajeId, editar),
    restaurarArchivos: () => restaurarArchivosH(),
    suscribirEventos: (sesionId, alRecibir) => suscribirEventosH(estado, sesionId, alRecibir),
    cambiarModo: (_sesionId, modo) => aplicarModoH(estado, modo),
    listarProveedores: () => listarProveedoresH(estado),
    cambiarModelo: (_sesionId, seleccion) => cambiarModeloH(estado, seleccion),
    compactar: (sesionId) => compactarH(estado, sesionId),
    obtenerContexto: (sesionId) => obtenerContextoH(estado, sesionId),
    cambiarPctCompactar: (_sesionId, pct) => cambiarPctCompactarH(estado, pct),
    listarComandos: () => listarComandosH(estado),
    obtenerTema: () => obtenerTemaH(estado),
    cambiarTema: (_sesionId, tema) => cambiarTemaH(estado, tema),
    obtenerAjustes: () => obtenerAjustesH(estado),
    cambiarAjustes: (_sesionId, parche) => cambiarAjustesH(estado, parche),
    buscarArchivos: (_sesionId, consulta) => buscarArchivosH(estado, consulta),
    reposGit: () => reposGitH(estado),
    estadoGit: (_sesionId, ruta) => estadoGitH(estado, ruta),
    accionGit: (_sesionId, accion, rutas, ruta) => accionGitH(estado, accion, rutas, ruta),
    listarArchivos: (_sesionId, ruta) => listarArchivosH(estado, ruta),
    leerArchivo: (_sesionId, ruta) => leerArchivoH(estado, ruta),
    listarConsolas: () => listarConsolasH(estado),
    crearConsola: (_sesionId, comando) => crearConsolaH(estado, comando),
    salidaConsola: (_sesionId, idEjecucion) => salidaConsolaH(estado, idEjecucion),
    escribirConsola: (_sesionId, idEjecucion, texto) => escribirConsolaH(estado, idEjecucion, texto),
    matarConsola: (_sesionId, idEjecucion) => matarConsolaH(estado, idEjecucion),
    cerrar: () => cerrarH(estado),
  };
}
