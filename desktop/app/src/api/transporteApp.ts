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
  /** [V100] Repos Git bajo el área activa (multi-repo del panel `Cambios`). */
  reposGit(sesionId: string): Promise<RepoGitVista[]>;
  /** [V100] Estado Git de un repo (`ruta` opaca de `reposGit`; ausente = raíz). */
  estadoGit(sesionId: string, ruta?: string): Promise<EstadoGitVista | null>;
  /** [V100] Preparar, quitar del índice o revertir archivos; estado resultante. */
  accionGit(
    sesionId: string,
    accion: AccionGit,
    rutas: string[],
    ruta?: string,
  ): Promise<EstadoGitVista | null>;
  /** [V100] Listado perezoso de un directorio del workspace (`ruta` relativa). */
  listarArchivos(sesionId: string, ruta: string): Promise<ListadoArchivos>;
  /** [V100] Contenido de un archivo para el visor con líneas. */
  leerArchivo(sesionId: string, ruta: string): Promise<ArchivoLeido>;
  /** [V100] Consolas vivas y recientes de la sesión (panel `Terminal`). */
  listarConsolas(sesionId: string): Promise<ConsolaVista[]>;
  /** [V100] Abre una consola propia del operador (`comando` opcional = shell). */
  crearConsola(sesionId: string, comando?: string): Promise<ConsolaVista>;
  /** [V100] Transcript retenido de una consola (backfill al seleccionarla). */
  salidaConsola(sesionId: string, idEjecucion: string): Promise<ConsolaVista>;
  /** [V100] Escribe texto en el stdin de una consola viva. */
  escribirConsola(sesionId: string, idEjecucion: string, texto: string): Promise<void>;
  /** [V100] Mata una consola viva (idempotente). */
  matarConsola(sesionId: string, idEjecucion: string): Promise<void>;
  /** [V101] Agregado del panel Ajustes (`GET /ajustes`); `null` sin soporte. */
  obtenerAjustes(sesionId: string): Promise<AjustesVista | null>;
  /** [V101] Interruptor de `[sentinela]` o quita de una regla guardada. */
  cambiarAjustes(sesionId: string, parche: ParcheAjustes): Promise<AjustesVista | null>;
  /** [V107] Comandos personalizados del workspace (`.glory/comandos/`). */
  listarComandos(sesionId: string): Promise<ComandoPersonalizado[]>;
  /** [V107] Tema guardado en la sesión (`GET /config`); `null` si no hay. */
  obtenerTema(sesionId: string): Promise<string | null>;
  /** [V107] Guarda el tema en la config de la sesión (`PATCH /config`). */
  cambiarTema(sesionId: string, tema: TemaVista): Promise<void>;
  cerrar(): void;
}
