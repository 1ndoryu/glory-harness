import type {
  AgenteEvento,
  DecisionAprobacion,
  ModoAgente,
  OpcionesTurno,
  Proyecto,
  Sesion,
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
  abrirSesion(sesionId: string): Promise<Sesion>;
  /** Devuelve el `turno_id` con el que llegan los eventos de este turno. */
  enviarTurno(sesionId: string, texto: string, opciones: OpcionesTurno): Promise<string>;
  cancelarTurno(sesionId: string, turnoId: string): Promise<void>;
  responderAprobacion(
    sesionId: string,
    aprobacionId: string,
    decision: DecisionAprobacion,
  ): Promise<void>;
  /** Suscribe a los eventos de la sesión; devuelve la función que desuscribe. */
  suscribirEventos(sesionId: string, alRecibir: (evento: AgenteEvento) => void): () => void;
  cambiarModo(sesionId: string, modo: ModoAgente): Promise<void>;
  cerrar(): void;
}
