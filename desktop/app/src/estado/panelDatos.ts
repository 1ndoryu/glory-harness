import { reconcile } from "solid-js/store";
import type { AccionGit, ConsolaVista, EntradaBusqueda, ZonaPanel } from "../api/tipos";
import { guardarEtiquetas, MAX_ETIQUETAS_POR_SESION, normalizarEtiqueta } from "./etiquetas";
import { conAviso, estado, setEstado, transporte } from "./nucleo";

/**
 * [V100] Acciones del panel de trabajo (`24CA-1` C4): `Cambios` (Git
 * multi-repo con staging/revertir), `Archivos` (árbol perezoso y visor),
 * `Terminal` (consolas), segundo panel en paralelo y etiquetas de sesión.
 * Se expanden en `acciones` de `tienda.ts`.
 */

function sesionActiva(): string | null {
  return estado.sesionActivaId;
}

// ── Cambios (Git) ────────────────────────────────────────────────────────

async function cargarGit(): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  setEstado("gitCargando", true);
  const repos = await conAviso(() => transporte.reposGit(id));
  if (repos === undefined) {
    setEstado("gitCargando", false);
    return;
  }
  setEstado("gitRepos", repos);
  const activo = repos.find((r) => r.ruta === estado.gitRepoRuta) ?? repos[0];
  setEstado("gitRepoRuta", activo?.ruta ?? "");
  await refrescarGitEstado();
}

async function refrescarGitEstado(): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  setEstado("gitCargando", true);
  const resultado = await conAviso(() => transporte.estadoGit(id, estado.gitRepoRuta));
  setEstado("gitCargando", false);
  if (resultado !== undefined) setEstado("gitEstado", resultado);
}

async function seleccionarRepoGit(ruta: string): Promise<void> {
  setEstado("gitRepoRuta", ruta);
  await refrescarGitEstado();
}

async function accionGit(accion: AccionGit, rutas: string[]): Promise<void> {
  const id = sesionActiva();
  if (id === null || rutas.length === 0) return;
  const nuevo = await conAviso(() => transporte.accionGit(id, accion, rutas, estado.gitRepoRuta));
  if (nuevo !== undefined && nuevo !== null) setEstado("gitEstado", nuevo);
}

// ── Archivos ─────────────────────────────────────────────────────────────

async function cargarArbol(ruta = ""): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  const listado = await conAviso(() => transporte.listarArchivos(id, ruta));
  if (listado === undefined) return;
  if (ruta.length === 0) setEstado("arbolRaiz", listado.entradas);
  else setEstado("arbol", (actual) => ({ ...actual, [ruta]: listado.entradas }));
}

async function alternarCarpeta(ruta: string): Promise<void> {
  if (estado.arbol[ruta] !== undefined) {
    /* [V100] setEstado con objeto fusiona claves en Solid; reconcile sí
     * elimina la clave de la carpeta plegada. */
    const copia: Record<string, EntradaBusqueda[]> = { ...estado.arbol };
    delete copia[ruta];
    setEstado("arbol", reconcile(copia));
    return;
  }
  await cargarArbol(ruta);
}

async function abrirArchivo(ruta: string): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  setEstado("archivoRuta", ruta);
  const leido = await conAviso(() => transporte.leerArchivo(id, ruta));
  if (leido !== undefined) setEstado("archivoVisto", leido);
}

function cerrarArchivo(): void {
  setEstado("archivoVisto", null);
  setEstado("archivoRuta", null);
}

// ── Terminal (consolas) ──────────────────────────────────────────────────

function fusionarConsolas(lista: ConsolaVista[], actuales: ConsolaVista[]): ConsolaVista[] {
  const porId = new Map(actuales.map((c) => [c.id, c]));
  const fusion = lista.map((c) => {
    const previa = porId.get(c.id);
    if (previa === undefined) return c;
    return { ...previa, comando: c.comando, viva: c.viva, codigo: c.codigo ?? previa.codigo };
  });
  const ids = new Set(lista.map((c) => c.id));
  return [...fusion, ...actuales.filter((c) => !ids.has(c.id))];
}

async function cargarConsolas(): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  const lista = await conAviso(() => transporte.listarConsolas(id));
  if (lista === undefined) return;
  const fusion = fusionarConsolas(lista, estado.consolas);
  setEstado("consolas", fusion);
  const activa = estado.consolaActivaId;
  if (activa === null || !fusion.some((c) => c.id === activa)) {
    setEstado("consolaActivaId", fusion[0]?.id ?? null);
  }
}

async function crearConsola(comando?: string): Promise<void> {
  const id = sesionActiva();
  if (id === null) return;
  const nueva = await conAviso(() => transporte.crearConsola(id, comando));
  if (nueva === undefined) return;
  setEstado("consolas", (actuales) => [...actuales.filter((c) => c.id !== nueva.id), nueva]);
  setEstado("consolaActivaId", nueva.id);
}

async function seleccionarConsola(idEjecucion: string): Promise<void> {
  setEstado("consolaActivaId", idEjecucion);
  const id = sesionActiva();
  if (id === null) return;
  const salida = await conAviso(() => transporte.salidaConsola(id, idEjecucion));
  if (salida === undefined) return;
  setEstado("consolas", (actuales) =>
    actuales.map((c) =>
      c.id === idEjecucion
        ? { ...c, viva: salida.viva, codigo: salida.codigo ?? c.codigo, lineas: salida.lineas.length > 0 ? salida.lineas : c.lineas }
        : c,
    ),
  );
}

async function escribirConsola(texto: string): Promise<void> {
  const id = sesionActiva();
  const activa = estado.consolaActivaId;
  if (id === null || activa === null) return;
  const consola = estado.consolas.find((c) => c.id === activa);
  if (consola === undefined || !consola.viva) return;
  await conAviso(() => transporte.escribirConsola(id, activa, texto + "\n"));
}

async function matarConsola(): Promise<void> {
  const id = sesionActiva();
  const activa = estado.consolaActivaId;
  if (id === null || activa === null) return;
  await conAviso(() => transporte.matarConsola(id, activa));
}

// ── Segundo panel en paralelo ────────────────────────────────────────────

function alternarPanelSecundario(): void {
  const abierto = !estado.panelSecundarioAbierto;
  setEstado("panelSecundarioAbierto", abierto);
  if (abierto && !estado.panelAbierto) setEstado("panelAbierto", true);
  if (abierto && estado.zonaPanelSecundaria === estado.zonaPanel) {
    setEstado("zonaPanelSecundaria", estado.zonaPanel === "archivos" ? "terminal" : "archivos");
  }
}

function cambiarZonaPanelSecundaria(zona: ZonaPanel): void {
  setEstado("zonaPanelSecundaria", zona);
}

function cerrarPanelSecundario(): void {
  setEstado("panelSecundarioAbierto", false);
}

// ── Etiquetas de sesión ──────────────────────────────────────────────────

function fijarEtiquetas(mapa: Record<string, string[]>): void {
  setEstado("etiquetas", reconcile(mapa));
  guardarEtiquetas(mapa);
}

function alternarEditorEtiqueta(sesionId: string): void {
  setEstado("edicionEtiquetaId", estado.edicionEtiquetaId === sesionId ? null : sesionId);
}

function agregarEtiqueta(sesionId: string, texto: string): void {
  const etiqueta = normalizarEtiqueta(texto);
  if (etiqueta.length === 0) return;
  const actuales = estado.etiquetas[sesionId] ?? [];
  if (actuales.includes(etiqueta) || actuales.length >= MAX_ETIQUETAS_POR_SESION) return;
  fijarEtiquetas({ ...estado.etiquetas, [sesionId]: [...actuales, etiqueta] });
}

function quitarEtiqueta(sesionId: string, etiqueta: string): void {
  const actuales = estado.etiquetas[sesionId] ?? [];
  const restantes = actuales.filter((e) => e !== etiqueta);
  const copia = { ...estado.etiquetas };
  if (restantes.length === 0) delete copia[sesionId];
  else copia[sesionId] = restantes;
  fijarEtiquetas(copia);
}

export const accionesPanel = {
  cargarGit,
  refrescarGitEstado,
  seleccionarRepoGit,
  accionGit,
  cargarArbol,
  alternarCarpeta,
  abrirArchivo,
  cerrarArchivo,
  cargarConsolas,
  crearConsola,
  seleccionarConsola,
  escribirConsola,
  matarConsola,
  alternarPanelSecundario,
  cambiarZonaPanelSecundaria,
  cerrarPanelSecundario,
  alternarEditorEtiqueta,
  agregarEtiqueta,
  quitarEtiqueta,
};
