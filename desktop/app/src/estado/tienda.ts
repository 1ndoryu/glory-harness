import { createStore } from "solid-js/store";
import { crearTransporte } from "../api/transporte";
import type {
  AccionPlan,
  DecisionAprobacion,
  EntradaBusqueda,
  ModoAgente,
  NivelRazonamiento,
  ResultadoPlan,
  SeleccionModelo,
  ZonaMovil,
  ZonaPanel,
} from "../api/tipos";
import { estadoInicial, metaInicial, usoInicial, type EstadoApp } from "./estado";
import {
  guardarPreferencias,
  idsEnOrdenManual,
  moverEnManual,
  type AgrupacionSesiones,
  type OrdenSesiones,
  type PreferenciasOrden,
} from "./ordenSesiones";
import { aplicarEvento, type ContextoEventos } from "./eventos";
import { aplicarTema, guardarTema, siguienteTema, type TemaApp } from "./tema";

const transporte = crearTransporte();
const [estado, setEstado] = createStore<EstadoApp>(estadoInicial());
export { estado };

const ORDEN_MODOS: ModoAgente[] = ["plan", "predeterminado", "autonomo"];
let secuencia = 0;
let desuscribir: (() => void) | null = null;

const siguienteId = (prefijo: string): string => {
  secuencia += 1;
  return `${prefijo}-${secuencia}`;
};

const contexto: ContextoEventos = { estado, setEstado, siguienteId };

function setError(error: unknown): void {
  const texto = error instanceof Error ? error.message : String(error);
  setEstado("aviso", { tipo: "error", texto });
}

async function conAviso<T>(tarea: () => Promise<T>): Promise<T | undefined> {
  try {
    return await tarea();
  } catch (error) {
    setError(error);
    return undefined;
  }
}

function desuscribirActual(): void {
  if (desuscribir !== null) desuscribir();
  desuscribir = null;
}

function limpiarTurno(): void {
  setEstado("mensajes", []);
  setEstado("tools", []);
  setEstado("usosTurno", []);
  setEstado("aprobacion", null);
  setEstado("plan", null);
  setEstado("archivosTramo", []);
  setEstado("borradorComposer", null);
  setEstado("tareas", []);
  setEstado("consola", []);
  setEstado("archivo", null);
  setEstado("turnoActivo", false);
  setEstado("turnoId", null);
  setEstado("aviso", null);
  setEstado("seleccion", null);
  setEstado("selectorModeloAbierto", false);
  setEstado("uso", usoInicial());
  setEstado("ocupacion", null);
  setEstado("meta", metaInicial());
}

async function cargarProveedores(sesionId: string): Promise<void> {
  const lista = await conAviso(() => transporte.listarProveedores(sesionId));
  if (lista !== undefined) setEstado("proveedores", lista);
}

async function activarSesion(sesionId: string): Promise<void> {
  const abierta = await transporte.abrirSesion(sesionId);
  desuscribirActual();
  limpiarTurno();
  setEstado("mensajes", abierta.mensajes);
  setEstado("tools", abierta.tools);
  setEstado("usosTurno", abierta.usosTurno);
  setEstado("uso", {
    prompt: abierta.uso.prompt,
    completacion: abierta.uso.completacion,
    cache: 0,
    llamadas: abierta.uso.llamadas,
  });
  if (abierta.uso.provider !== null || abierta.uso.modelo !== null) {
    setEstado("meta", (m) => ({ ...m, provider: abierta.uso.provider, modelo: abierta.uso.modelo }));
  }
  setEstado("sesionActivaId", abierta.sesion.id);
  desuscribir = transporte.suscribirEventos(abierta.sesion.id, (evento) => {
    aplicarEvento(evento, contexto);
    /* [V98] Al cerrar un turno en modo plan se refresca la propuesta
     * (GET /plan): el evento solo trae el conteo y el resumen. */
    if (evento.tipo === "done" && estado.modo === "plan") void refrescarPlan();
  });
  void cargarProveedores(abierta.sesion.id);
}

async function activarProyecto(proyectoId: string): Promise<void> {
  setEstado("proyectoActivoId", proyectoId);
  const sesiones = await transporte.listarSesiones(proyectoId);
  setEstado("sesiones", sesiones);
  const rama = await transporte.ramaActiva();
  if (rama.length > 0) {
    setEstado("proyectos", (lista) => lista.map((p) => (p.id === proyectoId ? { ...p, rama } : p)));
  }
  const primera = sesiones[0];
  if (primera !== undefined) {
    await activarSesion(primera.id);
    return;
  }
  desuscribirActual();
  limpiarTurno();
  setEstado("sesionActivaId", null);
}

async function iniciar(): Promise<void> {
  aplicarTema(estado.tema);
  setEstado("cargando", true);
  await conAviso(async () => {
    const proyectos = await transporte.listarProyectos();
    setEstado("proyectos", proyectos);
    const fijado = proyectos.find((p) => p.fijado) ?? proyectos[0];
    if (fijado !== undefined) await activarProyecto(fijado.id);
  });
  setEstado("cargando", false);
}

async function seleccionarProyecto(proyectoId: string): Promise<void> {
  if (proyectoId === estado.proyectoActivoId) return;
  await conAviso(() => activarProyecto(proyectoId));
}

async function seleccionarSesion(sesionId: string): Promise<void> {
  if (sesionId === estado.sesionActivaId) return;
  await conAviso(() => activarSesion(sesionId));
}

async function nuevaSesion(): Promise<void> {
  const proyectoId = estado.proyectoActivoId;
  if (proyectoId === null) return;
  await conAviso(async () => {
    const sesion = await transporte.crearSesion(proyectoId, "Nueva sesión");
    const sesiones = await transporte.listarSesiones(proyectoId);
    setEstado("sesiones", sesiones);
    await activarSesion(sesion.id);
  });
}

async function enviar(texto: string): Promise<void> {
  const limpio = texto.trim();
  const sesionId = estado.sesionActivaId;
  if (limpio.length === 0 || sesionId === null || estado.turnoActivo) return;
  const id = siguienteId("u");
  const mensaje = { id, rol: "usuario" as const, texto: limpio, razonamiento: "", enCurso: false };
  setEstado("mensajes", (lista) => [...lista, mensaje]);
  setEstado("turnoActivo", true);
  setEstado("aviso", null);
  setEstado("aprobacion", null);
  setEstado("plan", null);
  try {
    const turnoId = await transporte.enviarTurno(sesionId, limpio, { modo: estado.modo });
    setEstado("turnoId", turnoId);
  } catch (error) {
    setEstado("turnoActivo", false);
    setError(error);
  }
}

async function cancelar(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  const turnoId = estado.turnoId;
  if (sesionId === null || turnoId === null) {
    setEstado("turnoActivo", false);
    return;
  }
  await conAviso(() => transporte.cancelarTurno(sesionId, turnoId));
  setEstado("turnoActivo", false);
  setEstado("turnoId", null);
}

async function responder(decision: DecisionAprobacion, nota?: string): Promise<void> {
  const sesionId = estado.sesionActivaId;
  const aprobacion = estado.aprobacion;
  if (sesionId === null || aprobacion === null) return;
  setEstado("aprobacion", null);
  await conAviso(() => transporte.responderAprobacion(sesionId, aprobacion.id, decision, nota));
}

/** [V98] Aplica la propuesta devuelta por el transporte y avisa del efecto. */
function aplicarResultadoPlan(resultado: ResultadoPlan | null): void {
  if (resultado === null) return;
  setEstado("plan", resultado.plan.cambios.length > 0 ? resultado.plan : null);
  if (resultado.resultado.length > 0) {
    setEstado("aviso", { tipo: "info", texto: resultado.resultado });
  }
}

async function refrescarPlan(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const plan = await conAviso(() => transporte.obtenerPlan(sesionId));
  if (plan === undefined) return;
  setEstado("plan", plan !== null && plan.cambios.length > 0 ? plan : null);
}

async function accionPlan(accion: AccionPlan): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null || estado.turnoActivo) return;
  const resultado = await conAviso(() => transporte.accionPlan(sesionId, accion));
  aplicarResultadoPlan(resultado ?? null);
}

async function editarCambioPlan(ruta: string, contenido: string): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null) return;
  const resultado = await conAviso(() => transporte.editarPlan(sesionId, { ruta, contenido }));
  aplicarResultadoPlan(resultado ?? null);
}

/** [V98] Rebobina hasta un mensaje de usuario y reconcilia el historial. */
async function rebobinar(mensajeId: string, editar: boolean): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null || estado.turnoActivo) return;
  const texto = estado.mensajes.find((m) => m.id === mensajeId)?.texto ?? "";
  await conAviso(async () => {
    const r = await transporte.rebobinar(sesionId, mensajeId, editar);
    setEstado("mensajes", r.sesion.mensajes);
    setEstado("tools", r.sesion.tools);
    setEstado("usosTurno", r.sesion.usosTurno);
    setEstado("uso", {
      prompt: r.sesion.uso.prompt,
      completacion: r.sesion.uso.completacion,
      cache: 0,
      llamadas: r.sesion.uso.llamadas,
    });
    setEstado("archivosTramo", r.archivosTramo);
    setEstado("aprobacion", null);
    setEstado("plan", null);
    if (editar) setEstado("borradorComposer", texto);
  });
}

async function restaurarArchivos(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null || estado.archivosTramo.length === 0) return;
  const resumen = await conAviso(() => transporte.restaurarArchivos(sesionId));
  setEstado("archivosTramo", []);
  if (resumen !== undefined) setEstado("aviso", { tipo: "info", texto: resumen });
}

function ignorarArchivosTramo(): void {
  setEstado("archivosTramo", []);
}

function limpiarBorrador(): void {
  setEstado("borradorComposer", null);
}

async function cambiarModo(modo: ModoAgente): Promise<void> {
  setEstado("modo", modo);
  const sesionId = estado.sesionActivaId;
  if (sesionId !== null) await conAviso(() => transporte.cambiarModo(sesionId, modo));
}

async function ciclarModo(): Promise<void> {
  const actual = ORDEN_MODOS.indexOf(estado.modo);
  const siguiente = ORDEN_MODOS[(actual + 1) % ORDEN_MODOS.length];
  if (siguiente !== undefined) await cambiarModo(siguiente);
}

function seleccionBase(): SeleccionModelo {
  if (estado.seleccion !== null) return { ...estado.seleccion };
  return { provider: estado.meta.provider, modelo: estado.meta.modelo, razonamiento: null };
}

async function aplicarSeleccion(seleccion: SeleccionModelo): Promise<void> {
  setEstado("seleccion", seleccion);
  setEstado("selectorModeloAbierto", false);
  const sesionId = estado.sesionActivaId;
  if (sesionId !== null) await conAviso(() => transporte.cambiarModelo(sesionId, seleccion));
}

async function cambiarModelo(provider: string, modelo: string): Promise<void> {
  await aplicarSeleccion({ ...seleccionBase(), provider, modelo });
}

async function cambiarRazonamiento(nivel: NivelRazonamiento | null): Promise<void> {
  await aplicarSeleccion({ ...seleccionBase(), razonamiento: nivel });
}

async function compactar(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  if (sesionId === null || estado.turnoActivo) return;
  const resumen = await conAviso(() => transporte.compactar(sesionId));
  if (resumen !== undefined) setEstado("aviso", { tipo: "info", texto: resumen });
}

async function buscarArchivos(consulta: string): Promise<EntradaBusqueda[]> {
  const sesionId = estado.sesionActivaId;
  const limpia = consulta.trim();
  if (sesionId === null || limpia.length === 0) return [];
  const resultado = await transporte.buscarArchivos(sesionId, limpia);
  return resultado.entradas;
}

function fijarPreferenciasOrden(siguientes: PreferenciasOrden): void {
  setEstado("preferenciasOrden", siguientes);
  guardarPreferencias(siguientes);
}

function cambiarOrdenSesiones(orden: OrdenSesiones): void {
  setEstado("menuOrdenAbierto", false);
  fijarPreferenciasOrden({ ...estado.preferenciasOrden, orden });
}

function cambiarAgrupacionSesiones(agrupacion: AgrupacionSesiones): void {
  setEstado("menuOrdenAbierto", false);
  fijarPreferenciasOrden({ ...estado.preferenciasOrden, agrupacion });
}

function alternarMenuOrden(): void {
  setEstado("menuOrdenAbierto", !estado.menuOrdenAbierto);
}

function cerrarMenuOrden(): void {
  setEstado("menuOrdenAbierto", false);
}

function alternarFijada(sesionId: string): void {
  const prefs = estado.preferenciasOrden;
  const fijadas = prefs.fijadas.includes(sesionId)
    ? prefs.fijadas.filter((id) => id !== sesionId)
    : [...prefs.fijadas, sesionId];
  fijarPreferenciasOrden({ ...prefs, fijadas });
}

function moverSesionAntes(sesionId: string, destinoId: string, despues: boolean): void {
  const proyectoId = estado.proyectoActivoId;
  if (proyectoId === null || sesionId === destinoId) return;
  const prefs = estado.preferenciasOrden;
  const actual = idsEnOrdenManual(prefs, estado.sesiones, proyectoId);
  const manual = { ...prefs.manual, [proyectoId]: moverEnManual(actual, sesionId, destinoId, despues) };
  fijarPreferenciasOrden({ ...prefs, orden: "manual", manual });
}

function moverSesionIndice(sesionId: string, delta: number): void {
  const proyectoId = estado.proyectoActivoId;
  if (proyectoId === null) return;
  const prefs = estado.preferenciasOrden;
  const actual = idsEnOrdenManual(prefs, estado.sesiones, proyectoId);
  const i = actual.indexOf(sesionId);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= actual.length) return;
  const siguiente = [...actual];
  siguiente.splice(i, 1);
  siguiente.splice(j, 0, sesionId);
  fijarPreferenciasOrden({ ...prefs, orden: "manual", manual: { ...prefs.manual, [proyectoId]: siguiente } });
}

function abrirSelectorModelo(): void {
  setEstado("selectorModeloAbierto", true);
}

function cerrarSelectorModelo(): void {
  setEstado("selectorModeloAbierto", false);
}

function alternarSelectorModelo(): void {
  setEstado("selectorModeloAbierto", !estado.selectorModeloAbierto);
}

function alternarPanel(): void {
  const abierto = !estado.panelAbierto;
  setEstado("panelAbierto", abierto);
  setEstado("zonaMovil", abierto ? "panel" : "chat");
}

function abrirPanel(zona: ZonaPanel): void {
  setEstado("zonaPanel", zona);
  setEstado("panelAbierto", true);
  setEstado("zonaMovil", "panel");
}

function cambiarZonaPanel(zona: ZonaPanel): void {
  setEstado("zonaPanel", zona);
  setEstado("panelAbierto", true);
}

function cerrarPanel(): void {
  setEstado("panelAbierto", false);
  setEstado("zonaMovil", "chat");
}

function cambiarZonaMovil(zona: ZonaMovil): void {
  setEstado("zonaMovil", zona);
  if (zona === "panel" && !estado.panelAbierto) setEstado("panelAbierto", true);
}

function abrirPaleta(): void {
  setEstado("paletaAbierta", true);
}

function cerrarPaleta(): void {
  setEstado("paletaAbierta", false);
}

function fijarBusqueda(texto: string): void {
  setEstado("busqueda", texto);
}

function cerrarAviso(): void {
  setEstado("aviso", null);
}

function fijarTema(tema: TemaApp): void {
  setEstado("tema", tema);
  aplicarTema(tema);
  guardarTema(tema);
}

function ciclarTema(): void {
  fijarTema(siguienteTema(estado.tema));
}

function detener(): void {
  desuscribirActual();
  transporte.cerrar();
}

export const acciones = {
  iniciar,
  seleccionarProyecto,
  seleccionarSesion,
  nuevaSesion,
  enviar,
  cancelar,
  responder,
  accionPlan,
  editarCambioPlan,
  rebobinar,
  restaurarArchivos,
  ignorarArchivosTramo,
  limpiarBorrador,
  cambiarModo,
  ciclarModo,
  cambiarModelo,
  cambiarRazonamiento,
  compactar,
  buscarArchivos,
  abrirSelectorModelo,
  cerrarSelectorModelo,
  alternarSelectorModelo,
  cambiarOrdenSesiones,
  cambiarAgrupacionSesiones,
  alternarMenuOrden,
  cerrarMenuOrden,
  alternarFijada,
  moverSesionAntes,
  moverSesionIndice,
  alternarPanel,
  abrirPanel,
  cambiarZonaPanel,
  cerrarPanel,
  cambiarZonaMovil,
  abrirPaleta,
  cerrarPaleta,
  fijarBusqueda,
  cerrarAviso,
  fijarTema,
  ciclarTema,
  detener,
};

export const NOMBRE_TRANSPORTE = transporte.nombre;
