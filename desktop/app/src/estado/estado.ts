import type {
  AjustesVista,
  AprobacionVista,
  AvisoVista,
  ArchivoLeido,
  ComandoPersonalizado,
  ConsolaVista,
  ContextoVista,
  EntradaBusqueda,
  EstadoGitVista,
  MensajeVista,
  MetaVista,
  ModoAgente,
  PlanVista,
  ProveedorModelo,
  Proyecto,
  RepoGitVista,
  SeleccionModelo,
  Sesion,
  TareaVisible,
  ToolVista,
  UsoTokens,
  UsoTurnoVista,
  ZonaMovil,
  ZonaPanel,
} from "../api/tipos";
import { etiquetasGuardadas } from "./etiquetas";
import { historialGuardado } from "./historial";
import { preferenciasGuardadas, type PreferenciasOrden } from "./ordenSesiones";
import { temaGuardado, type TemaApp } from "./tema";

/** Forma completa del estado de la app (un solo store de Solid). */
export interface EstadoApp {
  cargando: boolean;
  transporte: string;
  proyectos: Proyecto[];
  proyectoActivoId: string | null;
  sesiones: Sesion[];
  sesionActivaId: string | null;
  mensajes: MensajeVista[];
  tools: ToolVista[];
  /** Uso y modelo persistidos por turno (pie de cada respuesta al recargar). */
  usosTurno: UsoTurnoVista[];
  aprobacion: AprobacionVista | null;
  /** [V98] Propuesta de Plan Mode pendiente de revisar (null = sin plan). */
  plan: PlanVista | null;
  /** [V98] Archivos del tramo rebobinado pendientes de restaurar (Tauri). */
  archivosTramo: string[];
  /** [V98] Texto que el composer debe cargar (editar tras rebobinar). */
  borradorComposer: string | null;
  /** [V99] Mensajes en cola: se envían al cerrar el turno actual. */
  cola: string[];
  /** [V99] Último desglose de contexto (evento o `GET /contexto`). */
  contexto: ContextoVista | null;
  /** [V99] Panel `/context` abierto sobre el composer. */
  contextoAbierto: boolean;
  /** [V101] Agregado del panel Ajustes (`GET /ajustes`) y su visibilidad. */
  ajustes: AjustesVista | null;
  ajustesAbierto: boolean;
  ajustesCargado: boolean;
  aviso: AvisoVista | null;
  uso: UsoTokens;
  ocupacion: number | null;
  meta: MetaVista;
  modo: ModoAgente;
  proveedores: ProveedorModelo[];
  seleccion: SeleccionModelo | null;
  selectorModeloAbierto: boolean;
  turnoId: string | null;
  turnoActivo: boolean;
  tareas: TareaVisible[];
  /** [V100] Consolas de la sesión (panel `Terminal`): vivas y archivadas. */
  consolas: ConsolaVista[];
  consolaActivaId: string | null;
  archivo: { ruta: string; descripcion: string } | null;
  /** [V100] Panel `Cambios`: repos Git del área, repo activo y su estado. */
  gitRepos: RepoGitVista[];
  gitRepoRuta: string;
  gitEstado: EstadoGitVista | null;
  gitCargando: boolean;
  /** [V100] Panel `Archivos`: raíz perezosa, hijos cargados y visor. */
  arbolRaiz: EntradaBusqueda[];
  arbol: Record<string, EntradaBusqueda[]>;
  archivoRuta: string | null;
  archivoVisto: ArchivoLeido | null;
  /** [V100] Segundo panel en paralelo (zona propia, oculto en móvil). */
  panelSecundarioAbierto: boolean;
  zonaPanelSecundaria: ZonaPanel;
  /** [V100] Etiquetas por sesión (persistidas) y editor abierto. */
  etiquetas: Record<string, string[]>;
  edicionEtiquetaId: string | null;
  busqueda: string;
  panelAbierto: boolean;
  zonaPanel: ZonaPanel;
  zonaMovil: ZonaMovil;
  paletaAbierta: boolean;
  /** Tema activo (24CA-1 F3a): claro, oscuro o analogico. */
  tema: TemaApp;
  /** [V107] Comandos personalizados del workspace (`.glory/comandos/`). */
  comandos: ComandoPersonalizado[];
  /** [V107] Historial de prompts del composer y posición al recorrerlo (↑/↓). */
  historialComposer: string[];
  indiceHistorial: number | null;
  /** Orden, agrupación y fijadas de la lista de sesiones (orden-sesiones, V93). */
  preferenciasOrden: PreferenciasOrden;
  menuOrdenAbierto: boolean;
}

/** Contadores de uso en cero (estado inicial y cambio de sesión). */
export function usoInicial(): UsoTokens {
  return { prompt: 0, completacion: 0, cache: 0, llamadas: 0 };
}

/** Meta de sesión vacía (estado inicial y cambio de sesión). */
export function metaInicial(): MetaVista {
  return {
    provider: null,
    modelo: null,
    ocupacion: null,
    skills: 0,
    herramientas: [],
    hallazgosSentinela: 0,
  };
}

export function estadoInicial(): EstadoApp {
  return {
    cargando: true,
    transporte: "mock",
    proyectos: [],
    proyectoActivoId: null,
    sesiones: [],
    sesionActivaId: null,
    mensajes: [],
    tools: [],
    usosTurno: [],
    aprobacion: null,
    plan: null,
    archivosTramo: [],
    borradorComposer: null,
    cola: [],
    contexto: null,
    contextoAbierto: false,
    ajustes: null,
    ajustesAbierto: false,
    ajustesCargado: false,
    aviso: null,
    uso: usoInicial(),
    ocupacion: null,
    meta: metaInicial(),
    modo: "predeterminado",
    proveedores: [],
    seleccion: null,
    selectorModeloAbierto: false,
    turnoId: null,
    turnoActivo: false,
    tareas: [],
    consolas: [],
    consolaActivaId: null,
    archivo: null,
    gitRepos: [],
    gitRepoRuta: "",
    gitEstado: null,
    gitCargando: false,
    arbolRaiz: [],
    arbol: {},
    archivoRuta: null,
    archivoVisto: null,
    panelSecundarioAbierto: false,
    zonaPanelSecundaria: "archivos",
    etiquetas: etiquetasGuardadas(),
    edicionEtiquetaId: null,
    busqueda: "",
    panelAbierto: false,
    zonaPanel: "cambios",
    zonaMovil: "chat",
    paletaAbierta: false,
    tema: temaGuardado(),
    comandos: [],
    historialComposer: historialGuardado(),
    indiceHistorial: null,
    preferenciasOrden: preferenciasGuardadas(),
    menuOrdenAbierto: false,
  };
}
