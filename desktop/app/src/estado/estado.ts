import type {
  AprobacionVista,
  AvisoVista,
  MensajeVista,
  MetaVista,
  ModoAgente,
  ProveedorModelo,
  Proyecto,
  SeleccionModelo,
  Sesion,
  TareaVisible,
  ToolVista,
  UsoTokens,
  UsoTurnoVista,
  ZonaMovil,
  ZonaPanel,
} from "../api/tipos";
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
  consola: string[];
  archivo: { ruta: string; descripcion: string } | null;
  busqueda: string;
  panelAbierto: boolean;
  zonaPanel: ZonaPanel;
  zonaMovil: ZonaMovil;
  paletaAbierta: boolean;
  /** Tema activo (24CA-1 F3a): claro, oscuro o analogico. */
  tema: TemaApp;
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
    consola: [],
    archivo: null,
    busqueda: "",
    panelAbierto: false,
    zonaPanel: "cambios",
    zonaMovil: "chat",
    paletaAbierta: false,
    tema: temaGuardado(),
    preferenciasOrden: preferenciasGuardadas(),
    menuOrdenAbierto: false,
  };
}
