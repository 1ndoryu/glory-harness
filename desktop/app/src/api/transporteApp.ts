import type {
  AccionPlan,
  AgenteEvento,
  ContextoVista,
  DecisionAprobacion,
  EdicionPlan,
  ModoAgente,
  OpcionesTurno,
  PlanVista,
  ProveedorModelo,
  Proyecto,
  ResultadoBusqueda,
  ResultadoPlan,
  ResultadoRebobinado,
  Sesion,
  SesionAbierta,
  SeleccionModelo,
} from "./tipos";

/**
 * Contrato único de transporte de la app (24CA-1 F0).
 *
 * Tres adaptadores lo implementan sin cambiar la UI:
 * - `transporteMock`: datos y streaming simulados en memoria (desarrollo/pruebas).
 * - `transporteTauri`: `invoke` + `listen("agente-evento")` (PC y móvil Tauri 2).
 * - `transporteHttpSse`: REST + SSE contra `cli/src/comandos/web/` (móvil/PWA).
 */
export interface TransporteApp {
  readonly nombre: string;
  listarProyectos(): Promise<Proyecto[]>;
  listarSesiones(proyectoId: string): Promise<Sesion[]>;
  crearSesion(proyectoId: string, titulo?: string): Promise<Sesion>;
  /** Carga la sesión con su historial (mensajes, tools, uso y usos por turno). */
  abrirSesion(sesionId: string): Promise<SesionAbierta>;
  /** Rama Git del proyecto activo; cadena vacía si no es repo o falla. */
  ramaActiva(): Promise<string>;
  /** Devuelve el `turno_id` con el que llegan los eventos de este turno. */
  enviarTurno(sesionId: string, texto: string, opciones: OpcionesTurno): Promise<string>;
  cancelarTurno(sesionId: string, turnoId: string): Promise<void>;
  responderAprobacion(
    sesionId: string,
    aprobacionId: string,
    decision: DecisionAprobacion,
    nota?: string,
  ): Promise<void>;
  /** [V98] Propuesta de Plan Mode vigente; `null` si no hay o no se soporta. */
  obtenerPlan(sesionId: string): Promise<PlanVista | null>;
  /** [V98] Aplicar, descartar o deshacer (checkpoint) la propuesta. */
  accionPlan(sesionId: string, accion: AccionPlan): Promise<ResultadoPlan | null>;
  /** [V98] Sustituir el contenido propuesto de un cambio. */
  editarPlan(sesionId: string, edicion: EdicionPlan): Promise<ResultadoPlan | null>;
  /** [V98] Rebobinar la conversación hasta un mensaje de usuario. */
  rebobinar(
    sesionId: string,
    mensajeId: string,
    editar: boolean,
  ): Promise<ResultadoRebobinado>;
  /** [V98] Restaurar los archivos del último tramo rebobinado (Tauri). */
  restaurarArchivos(sesionId: string): Promise<string>;
  /** Suscribe a los eventos de la sesión; devuelve la función que desuscribe. */
  suscribirEventos(sesionId: string, alRecibir: (evento: AgenteEvento) => void): () => void;
  cambiarModo(sesionId: string, modo: ModoAgente): Promise<void>;
  listarProveedores(sesionId: string): Promise<ProveedorModelo[]>;
  cambiarModelo(sesionId: string, seleccion: SeleccionModelo): Promise<void>;
  /** Compacta el contexto y devuelve el resumen legible para el aviso. */
  compactar(sesionId: string): Promise<string>;
  /** [V99] Desglose de contexto y umbral de auto-compactación (`/context`). */
  obtenerContexto(sesionId: string): Promise<ContextoVista | null>;
  /** [V99] Cambia la fracción 0..1 a la que se auto-compacta el contexto. */
  cambiarPctCompactar(sesionId: string, pct: number): Promise<void>;
  /** Busca archivos por nombre en el workspace activo (`@archivo`). */
  buscarArchivos(sesionId: string, consulta: string): Promise<ResultadoBusqueda>;
  cerrar(): void;
}
