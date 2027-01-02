import type { TransporteApp } from "./transporteApp";
import type {
  AccionGit,
  AccionPlan,
  AgenteEvento,
  AjustesVista,
  ArchivoLeido,
  ComandoPersonalizado,
  ConsolaVista,
  DecisionAprobacion,
  EdicionPlan,
  EstadoGitVista,
  LineaConsolaVista,
  ListadoArchivos,
  ModoAgente,
  OpcionesTurno,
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
} from "./tipos";
import {
  aHistorial,
  aProyecto,
  aResumenUso,
  aSesion,
  mensajeDe,
  ramaDeResumen,
  respuestaTauri,
  textoCompactacion,
  type CargaConversacionCruda,
  type ConversacionCruda,
  type ResumenCompactacion,
  type ResumenRepoCrudo,
  type WorkspaceCrudo,
} from "./mapeo";

/**
 * Adaptador Tauri (`invoke` + `listen`) para PC y móvil nativo (24CA-1 F1).
 *
 * Usa el puente global que expone `tauri.conf.json` (`withGlobalTauri: true`):
 * `window.__TAURI__.core.invoke` y `window.__TAURI__.event.listen`, sin añadir
 * `@tauri-apps/api` como dependencia. Los nombres de comando y argumentos son
 * los de `desktop/src-tauri/src/` (el front legacy usa los mismos).
 */

interface TauriGlobal {
  core: { invoke<T>(comando: string, argumentos?: Record<string, unknown>): Promise<T> };
  event: {
    listen<T>(evento: string, manejador: (e: { payload: T }) => void): Promise<() => void>;
  };
}

declare global {
  interface Window {
    __TAURI__?: TauriGlobal;
  }
}

/** Panel único de la app (el backend admite `principal` y `lateral`). */
const PANEL = "principal";

interface EstadoTauri {
  proyectos: Map<string, Proyecto>;
  activaId: string | null;
  sesiones: Map<string, Sesion>;
  /** Último modo aplicado al runtime; `null` = desconocido (reconfigurar). */
  modo: ModoAgente | null;
  secuencia: number;
  errorVisto: boolean;
  bajas: Array<() => void>;
}

/** `true` si la app corre dentro del WebView de Tauri. */
export function hayTauri(): boolean {
  return typeof window !== "undefined" && window.__TAURI__ !== undefined;
}

function puente(): TauriGlobal {
  const tauri = window.__TAURI__;
  if (tauri === undefined) throw new Error("puente Tauri no disponible");
  return tauri;
}

async function invocar<T>(comando: string, argumentos?: Record<string, unknown>): Promise<T> {
  return puente().core.invoke<T>(comando, argumentos);
}

async function listarProyectosT(estado: EstadoTauri): Promise<Proyecto[]> {
  const r = await invocar<{ workspaces: WorkspaceCrudo[]; activa: WorkspaceCrudo | null }>(
    "workspaces_listar",
  );
  estado.proyectos = new Map(r.workspaces.map((w) => [w.id, aProyecto(w)]));
  estado.activaId = r.activa?.id ?? null;
  return [...estado.proyectos.values()];
}

/** Activa el área del proyecto en la sesión (el runtime trabaja en esa carpeta). */
async function asegurarProyectoT(estado: EstadoTauri, proyectoId: string): Promise<void> {
  if (estado.activaId === proyectoId) return;
  if (!estado.proyectos.has(proyectoId)) await listarProyectosT(estado);
  const proyecto = estado.proyectos.get(proyectoId);
  if (proyecto === undefined) throw new Error(`proyecto desconocido: ${proyectoId}`);
  await invocar("workspace_activar_por_ruta", { ruta: proyecto.ruta });
  estado.activaId = proyectoId;
  estado.modo = null;
}

async function listarSesionesT(estado: EstadoTauri, proyectoId: string): Promise<Sesion[]> {
  await asegurarProyectoT(estado, proyectoId);
  const crudas = await invocar<ConversacionCruda[]>("listar_conversaciones");
  const lista = crudas
    .filter((c) => c.workspace_id === proyectoId && c.archivada !== true)
    .map((c) => aSesion(c, proyectoId));
  for (const sesion of lista) estado.sesiones.set(sesion.id, sesion);
  return lista;
}

async function crearSesionT(estado: EstadoTauri, proyectoId: string, titulo: string): Promise<Sesion> {
  await asegurarProyectoT(estado, proyectoId);
  const cruda = await invocar<ConversacionCruda>("conversacion_nueva", { titulo, panelId: PANEL });
  const sesion = aSesion(cruda, proyectoId);
  estado.sesiones.set(sesion.id, sesion);
  return sesion;
}

async function abrirSesionT(estado: EstadoTauri, sesionId: string): Promise<SesionAbierta> {
  const cargada = await invocar<CargaConversacionCruda>("cargar_conversacion", {
    id: sesionId,
    panelId: PANEL,
  });
  const cache = estado.sesiones.get(sesionId);
  const sesion: Sesion =
    cache !== undefined
      ? { ...cache, titulo: cargada.titulo }
      : { id: cargada.id, proyectoId: estado.activaId ?? "", titulo: cargada.titulo, actualizada: "" };
  return { sesion, ...aHistorial(cargada), uso: aResumenUso(cargada) };
}

/** Rama del repo raíz del área activa; vacío si no es repo o Git falla. */
async function ramaActivaT(): Promise<string> {
  try {
    const lote = await invocar<ResumenRepoCrudo[]>("workspace_git_resumen", { profundidad: 0 });
    return ramaDeResumen(lote);
  } catch {
    // Git es opcional en la app: sin repo la rama simplemente no se pinta.
    return "";
  }
}

interface ProveedorTauri {
  id: string;
  modelos: string[];
  claves: number;
}

async function listarProveedoresT(): Promise<ProveedorModelo[]> {
  const lista = await invocar<ProveedorTauri[]>("proveedores_disponibles");
  return lista.map((p) => ({ id: p.id, modelos: [...p.modelos], claves: p.claves }));
}

/** None conserva el valor vigente en reconfigurar del servicio. */
async function cambiarModeloT(seleccion: SeleccionModelo): Promise<void> {
  await invocar("reconfigurar_sesion", {
    provider: seleccion.provider,
    modelo: seleccion.modelo,
    modo: null,
    razonamiento: seleccion.razonamiento,
  });
}

async function compactarT(): Promise<string> {
  const r = await invocar<ResumenCompactacion>("compactar_conversacion", {
    panelId: PANEL,
    instruccion: null,
  });
  return textoCompactacion(r);
}

async function buscarArchivosT(consulta: string): Promise<ResultadoBusqueda> {
  return invocar<ResultadoBusqueda>("workspace_buscar", {
    consulta,
    rutaRelativa: null,
    limiteResultados: 8,
  });
}

interface ConsolaCrudaTauri {
  id_ejecucion: string;
  comando: string;
  viva?: boolean;
  codigo_salida?: number | null;
  origen?: string;
  lineas?: LineaConsolaVista[];
}

function aConsolaTauri(cruda: ConsolaCrudaTauri): ConsolaVista {
  return {
    id: cruda.id_ejecucion,
    comando: cruda.comando,
    viva: cruda.viva === true,
    codigo: cruda.codigo_salida ?? null,
    origen: cruda.origen === "usuario" ? "usuario" : "agente",
    lineas: (cruda.lineas ?? []).map((l) => ({
      flujo: l.flujo === "stderr" ? "stderr" : "stdout",
      linea: l.linea,
    })),
  };
}

async function reposGitT(): Promise<RepoGitVista[]> {
  const lista = await invocar<RepoGitVista[]>("workspace_git_repos", { profundidad: 2 });
  return (lista ?? []).map((r) => ({ nombre: r.nombre, ruta: r.ruta, prefijo: r.prefijo }));
}

async function estadoGitT(ruta?: string): Promise<EstadoGitVista | null> {
  if (ruta !== undefined && ruta.length > 0) {
    return invocar<EstadoGitVista>("workspace_git_estado_en", { ruta });
  }
  return invocar<EstadoGitVista>("workspace_git_estado");
}

/** [V100] El escritorio Tauri aún no expone staging/revertir (pendiente). */
async function accionGitT(
  _accion: AccionGit,
  _rutas: string[],
  _ruta?: string,
): Promise<EstadoGitVista | null> {
  throw new Error("preparar, quitar y revertir solo están disponibles en la versión web");
}

async function listarArchivosT(ruta: string): Promise<ListadoArchivos> {
  return invocar<ListadoArchivos>("workspace_listar_entrada", {
    rutaRelativa: ruta,
    profundidad: 0,
  });
}

async function leerArchivoT(ruta: string): Promise<ArchivoLeido> {
  return invocar<ArchivoLeido>("workspace_leer_archivo", {
    rutaRelativa: ruta,
    limiteBytes: null,
  });
}

async function listarConsolasT(): Promise<ConsolaVista[]> {
  const lista = await invocar<ConsolaCrudaTauri[]>("consolas_listar");
  return (lista ?? []).map((c) => aConsolaTauri({ ...c, lineas: [] }));
}

async function crearConsolaT(comando?: string): Promise<ConsolaVista> {
  const r = await invocar<ConsolaCrudaTauri>("consola_crear", {
    comando: comando ?? null,
  });
  return aConsolaTauri({ ...r, viva: true, codigo_salida: null, lineas: [] });
}

async function salidaConsolaT(idEjecucion: string): Promise<ConsolaVista> {
  const r = await invocar<ConsolaCrudaTauri>("consola_salida", { idEjecucion });
  return aConsolaTauri(r);
}

async function escribirConsolaT(idEjecucion: string, texto: string): Promise<void> {
  await invocar<number>("consola_escribir", { idEjecucion, texto });
}

async function matarConsolaT(idEjecucion: string): Promise<void> {
  await invocar<boolean>("consola_matar", { idEjecucion });
}

async function aplicarModoT(estado: EstadoTauri, modo: ModoAgente): Promise<void> {
  await invocar("reconfigurar_sesion", {
    provider: null,
    modelo: null,
    modo,
    razonamiento: null,
  });
  estado.modo = modo;
}

async function enviarTurnoT(
  estado: EstadoTauri,
  _sesionId: string,
  texto: string,
  opciones: OpcionesTurno,
): Promise<string> {
  if (estado.modo !== opciones.modo) await aplicarModoT(estado, opciones.modo);
  estado.errorVisto = false;
  await invocar("enviar_turno", { mensaje: texto, panelId: PANEL, soloLectura: false });
  estado.secuencia += 1;
  /* Tauri no devuelve el `turno_id` en `enviar_turno`: el id real llega en
   * `done`, y `cancelar_turno` opera por panel. El store solo usa este valor
   * para pasarlo de vuelta a `cancelarTurno`. */
  return `tauri-${estado.secuencia}`;
}

async function responderAprobacionT(
  _estado: EstadoTauri,
  aprobacionId: string,
  decision: DecisionAprobacion,
  nota?: string,
): Promise<void> {
  await invocar("responder_aprobacion", {
    id: aprobacionId,
    respuesta: respuestaTauri(decision, nota),
  });
}

/** [V98] El escritorio Tauri aún no expone comandos de plan (pendiente). */
async function obtenerPlanT(): Promise<PlanVista | null> {
  return null;
}

async function sinPlanT(): Promise<ResultadoPlan | null> {
  return null;
}

/** [V98] Rewind del escritorio: comando existente `rewind_conversacion`. */
async function rebobinarT(
  estado: EstadoTauri,
  sesionId: string,
  mensajeId: string,
  editar: boolean,
): Promise<ResultadoRebobinado> {
  const cargada = await invocar<CargaConversacionCruda & { archivos_tramo?: string[] }>(
    "rewind_conversacion",
    { hastaMensajeId: mensajeId, editar, panelId: PANEL },
  );
  const cache = estado.sesiones.get(sesionId);
  const sesion: Sesion =
    cache !== undefined
      ? { ...cache, titulo: cargada.titulo }
      : { id: cargada.id, proyectoId: estado.activaId ?? "", titulo: cargada.titulo, actualizada: "" };
  return {
    sesion: { sesion, ...aHistorial(cargada), uso: aResumenUso(cargada) },
    archivosTramo: cargada.archivos_tramo ?? [],
  };
}

/** [V98] Restaurar archivos del tramo rebobinado (comando existente). */
async function restaurarArchivosT(): Promise<string> {
  const r = await invocar<{
    archivos?: string[];
    restaurados?: Array<{ ruta?: string }>;
    omitidos?: Array<{ ruta?: string }>;
  }>("restaurar_archivos_tramo", { panelId: PANEL });
  const restaurados = r.restaurados?.length ?? 0;
  const omitidos = r.omitidos?.length ?? 0;
  return `archivos restaurados: ${restaurados}${omitidos > 0 ? ` · omitidos: ${omitidos}` : ""}`;
}

function suscribirEventosT(
  estado: EstadoTauri,
  _sesionId: string,
  alRecibir: (evento: AgenteEvento) => void,
): () => void {
  let cancelado = false;
  const altas: Array<() => void> = [];
  const guardar = (baja: () => void): void => {
    if (cancelado) baja();
    else altas.push(baja);
  };
  const fallo = (error: unknown): void => {
    if (!cancelado) alRecibir({ tipo: "error", mensaje: mensajeDe(error), retryable: true });
  };
  const tauri = puente();
  void tauri.event
    .listen<AgenteEvento>("agente-evento", (e) => {
      if (e.payload.tipo === "error") estado.errorVisto = true;
      alRecibir(e.payload);
    })
    .then(guardar)
    .catch(fallo);
  void tauri.event
    .listen<{ ok: boolean; error?: string }>("turno-fin", (e) => {
      const error = e.payload.error ?? "";
      if (!e.payload.ok && error.length > 0 && !estado.errorVisto) {
        alRecibir({ tipo: "error", mensaje: error, retryable: true });
      }
    })
    .then(guardar)
    .catch(fallo);
  const desuscribir = (): void => {
    cancelado = true;
    for (const baja of altas.splice(0)) baja();
  };
  estado.bajas.push(desuscribir);
  return desuscribir;
}

function cerrarT(estado: EstadoTauri): void {
  for (const baja of estado.bajas.splice(0)) baja();
}

export function crearTransporteTauri(): TransporteApp {
  const estado: EstadoTauri = {
    proyectos: new Map(),
    activaId: null,
    sesiones: new Map(),
    modo: null,
    secuencia: 0,
    errorVisto: false,
    bajas: [],
  };
  return {
    nombre: "tauri",
    listarProyectos: () => listarProyectosT(estado),
    listarSesiones: (proyectoId) => listarSesionesT(estado, proyectoId),
    crearSesion: (proyectoId, titulo = "Nueva sesión") => crearSesionT(estado, proyectoId, titulo),
    abrirSesion: (sesionId) => abrirSesionT(estado, sesionId),
    ramaActiva: () => ramaActivaT(),
    enviarTurno: (sesionId, texto, opciones) => enviarTurnoT(estado, sesionId, texto, opciones),
    cancelarTurno: () => invocar<void>("cancelar_turno", { panelId: PANEL }),
    responderAprobacion: (_sesionId, aprobacionId, decision, nota) =>
      responderAprobacionT(estado, aprobacionId, decision, nota),
    obtenerPlan: () => obtenerPlanT(),
    accionPlan: (_sesionId: string, _accion: AccionPlan) => sinPlanT(),
    editarPlan: (_sesionId: string, _edicion: EdicionPlan) => sinPlanT(),
    rebobinar: (sesionId, mensajeId, editar) => rebobinarT(estado, sesionId, mensajeId, editar),
    restaurarArchivos: () => restaurarArchivosT(),
    suscribirEventos: (sesionId, alRecibir) => suscribirEventosT(estado, sesionId, alRecibir),
    cambiarModo: (_sesionId, modo) => aplicarModoT(estado, modo),
    listarProveedores: () => listarProveedoresT(),
    cambiarModelo: (_sesionId, seleccion) => cambiarModeloT(seleccion),
    compactar: () => compactarT(),
    obtenerContexto: async () => null,
    cambiarPctCompactar: async () => undefined,
    obtenerAjustes: async (): Promise<AjustesVista | null> => null,
    cambiarAjustes: async (): Promise<AjustesVista | null> => null,
    /* [V107] Sin comando Tauri todavía: la app de escritorio usa el tema local. */
    listarComandos: async (): Promise<ComandoPersonalizado[]> => [],
    obtenerTema: async () => null,
    cambiarTema: async () => undefined,
    buscarArchivos: (_sesionId, consulta) => buscarArchivosT(consulta),
    reposGit: () => reposGitT(),
    estadoGit: (_sesionId, ruta) => estadoGitT(ruta),
    accionGit: (_sesionId, accion, rutas, ruta) => accionGitT(accion, rutas, ruta),
    listarArchivos: (_sesionId, ruta) => listarArchivosT(ruta),
    leerArchivo: (_sesionId, ruta) => leerArchivoT(ruta),
    listarConsolas: () => listarConsolasT(),
    crearConsola: (_sesionId, comando) => crearConsolaT(comando),
    salidaConsola: (_sesionId, idEjecucion) => salidaConsolaT(idEjecucion),
    escribirConsola: (_sesionId, idEjecucion, texto) => escribirConsolaT(idEjecucion, texto),
    matarConsola: (_sesionId, idEjecucion) => matarConsolaT(idEjecucion),
    cerrar: () => cerrarT(estado),
  };
}
