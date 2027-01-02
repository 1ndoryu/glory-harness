/**
 * Contrato del front nuevo (24CA-1 F0).
 *
 * `AgenteEvento` es el espejo TypeScript de `core/src/contrato/evento.rs`
 * (`#[serde(tag = "tipo", rename_all = "snake_case")]`): mismos nombres de
 * variante y de campo. Cualquier cambio en el enum Rust se refleja aquí.
 */

export type ModoAgente = "plan" | "predeterminado" | "autonomo";
export type ZonaPanel = "cambios" | "archivos" | "terminal" | "tareas" | "meta";
/** [V100] Acción del panel `Cambios` sobre archivos con cambios. */
export type AccionGit = "preparar" | "quitar" | "revertir";
export type ZonaMovil = "lateral" | "chat" | "panel";
export type EstadoTurno = "inactivo" | "recibiendo" | "error";
export type DecisionAprobacion =
  | "permitir"
  | "permitir_sesion"
  | "permitir_siempre"
  | "rechazar";
/** Acción sobre la propuesta de Plan Mode (24CA-1 C2). */
export type AccionPlan = "aplicar" | "descartar" | "deshacer";
export type FlujoConsola = "stdout" | "stderr";
export type EstadoTareaVisible = "pendiente" | "en_curso" | "completada";

export interface Proyecto {
  id: string;
  nombre: string;
  ruta: string;
  rama: string;
  fijado: boolean;
}

export interface Sesion {
  id: string;
  proyectoId: string;
  titulo: string;
  /** Etiqueta compacta de tiempo (ahora, 4m, 2h, 3d, dd/mm). */
  actualizada: string;
  /** ISO de creación (orden «Creada») y de última actividad (orden «Reciente»). */
  creadaEn?: string;
  actualizadaEn?: string;
}

/** Uso y modelo del último turno de una sesión (restaurado al abrirla). */
export interface ResumenUsoSesion {
  provider: string | null;
  modelo: string | null;
  prompt: number;
  completacion: number;
  llamadas: number;
}

/** Uso y modelo persistidos de un turno (ancla del pie de cada respuesta). */
export interface UsoTurnoVista {
  turnoEn: string;
  provider: string | null;
  modelo: string | null;
  prompt: number;
  completacion: number;
}

/** Sesión abierta con su historial persistido (mensajes, tools, uso y usos por turno). */
export interface SesionAbierta {
  sesion: Sesion;
  mensajes: MensajeVista[];
  tools: ToolVista[];
  uso: ResumenUsoSesion;
  usosTurno: UsoTurnoVista[];
}

export interface UsoTokens {
  prompt: number;
  completacion: number;
  cache: number;
  llamadas: number;
}

export interface OpcionesTurno {
  modo: ModoAgente;
}

export type NivelRazonamiento = "none" | "low" | "medium" | "high";

/** Proveedor y modelos reales del catálogo (proveedores_disponibles / web). */
export interface ProveedorModelo {
  id: string;
  modelos: string[];
  claves: number;
}

/** Selección de modelo/razonamiento; null = conservar el valor vigente. */
export interface SeleccionModelo {
  provider: string | null;
  modelo: string | null;
  razonamiento: NivelRazonamiento | null;
}

/** Entrada de `workspace_buscar` / `GET /files/buscar`. */
export interface EntradaBusqueda {
  ruta: string;
  nombre: string;
  tipo: string;
  tamano: number | null;
  modificado_en: string | null;
  ignorado: boolean;
  hijos: EntradaBusqueda[] | null;
}

export interface ResultadoBusqueda {
  consulta: string;
  entradas: EntradaBusqueda[];
  truncado: boolean;
  excluidas: string[];
}

export interface TelemetriaTool {
  tool: string;
  usos: number;
  fallos: number;
  duracion_ms_total: number;
}

export interface TareaVisible {
  id: number;
  texto: string;
  estado: EstadoTareaVisible;
}

/** Evento de un turno (contrato estable core/CLI/daemon/app). */
export type AgenteEvento =
  | { tipo: "token"; texto: string }
  | { tipo: "razonamiento"; texto: string }
  | { tipo: "razonamiento_delta"; texto: string }
  | { tipo: "tool_start"; tool: string; argumentos: Record<string, unknown> }
  | {
      tipo: "tool_result";
      tool: string;
      ok: boolean;
      resumen: string;
      diff?: string;
      consola_id?: string;
      /** [V97] Salida recortada de la tool (tarjeta de la app). */
      salida?: string;
    }
  | { tipo: "requiere_aprobacion"; tool: string; argumentos: Record<string, unknown> }
  | {
      tipo: "peticion_aprobacion";
      id: string;
      tool: string;
      argumentos: Record<string, unknown>;
      clasificacion: string;
    }
  | { tipo: "pregunta"; id: string; texto: string; opciones?: string[] }
  | { tipo: "permiso_denegado"; tool: string; motivo: string }
  | { tipo: "subagente_inicio"; perfil: string; instruccion: string }
  | { tipo: "plan_propuesto"; cambios: number; resumen: string }
  | { tipo: "subagente_fin"; resumen: string; ok: boolean; parcial: boolean }
  | {
      tipo: "usage";
      tokens_prompt: number;
      tokens_complecion: number;
      ocupacion_pct?: number;
      provider?: string;
      modelo?: string;
    }
  | { tipo: "usage_cache"; tokens_cache: number }
  | { tipo: "contexto"; skills: number }
  | {
      tipo: "contexto_detalle";
      max_ventana: number;
      reserva_salida: number;
      system_instrucciones: number;
      definiciones_tools: number;
      mensajes: number;
      resultados_tools: number;
      total_entrada: number;
      ocupacion_pct: number;
    }
  | {
      tipo: "telemetria";
      conversacion_id: string;
      motivo_cierre: string;
      compactaciones: number;
      denegaciones: number;
      subagentes_parciales: number;
      reintentos_sin_edicion: number;
      sentinela_bloqueos: number;
      sentinela_hallazgos: number;
      sentinela_resueltos: number;
      herramientas: TelemetriaTool[];
    }
  | { tipo: "error"; mensaje: string; retryable: boolean }
  | { tipo: "done"; turno_id: string }
  | {
      tipo: "tool_navegador";
      accion: string;
      ok: boolean;
      url?: string;
      selector?: string;
      captura_base64?: string;
      descripcion: string;
    }
  | { tipo: "mostrar_archivo"; ruta: string; descripcion: string }
  | { tipo: "tareas_actualizadas"; items: TareaVisible[] }
  | { tipo: "meta_lograda"; meta: string; lograda_en: string; elapsed_ms: number; turno_id: string }
  | { tipo: "meta_pausada_por_bloqueo"; motivo: string; turnos: number }
  | { tipo: "consola_inicio"; id_ejecucion: string; comando: string; conversacion_id: string }
  | { tipo: "consola_chunk"; id_ejecucion: string; flujo: FlujoConsola; linea: string }
  | {
      tipo: "consola_fin";
      id_ejecucion: string;
      codigo: number | null;
      truncada: boolean;
      duracion_ms: number;
    };

/** Mensaje tal como lo pinta la vista (usuario o agente). */
export interface MensajeVista {
  id: string;
  rol: "usuario" | "agente";
  texto: string;
  razonamiento: string;
  enCurso: boolean;
  /** `creado_en` persistido; ausente en mensajes vivos de la sesión. */
  creadoEn?: string;
  /** [V98] Mensaje de usuario persistido al que se puede rebobinar. */
  rebobinable?: boolean;
}

/** Tarjeta de una tool dentro del turno visible. */
export interface ToolVista {
  id: string;
  tool: string;
  estado: "iniciada" | "ok" | "fallo" | "aprobacion";
  resumen: string;
  diff: string;
  /** [V97] Salida recortada de la tool (vacía si no hay). */
  salida: string;
  argumentos: string;
  /** `turno_en` persistido; ausente en tools vivas de la sesión. */
  turnoEn?: string;
}

/** Aprobación inline pendiente de respuesta (`y`/`s`/`a`/`n`). */
export interface AprobacionVista {
  id: string;
  tool: string;
  clasificacion: string;
  argumentos: string;
  /** [V98] Argumentos crudos para el preview (comando, ruta, parche). */
  argumentosCrudos: Record<string, unknown>;
}

/** Cambio propuesto por el Plan Mode (vista de revisión, 24CA-1 C2). */
export interface PlanCambioVista {
  ruta: string;
  diff: string;
  antes: string;
  despues: string;
}

/** Propuesta de Plan Mode vigente en la sesión. */
export interface PlanVista {
  cambios: PlanCambioVista[];
  aplicado: boolean;
  resumen: string;
}

/** [V99] Desglose de la ventana de contexto (`/context` y chip `ctx N%`). */
export interface ContextoVista {
  max_ventana: number;
  reserva_salida: number;
  system_instrucciones: number;
  definiciones_tools: number;
  mensajes: number;
  resultados_tools: number;
  total_entrada: number;
  ocupacion_pct: number;
  /** Umbral efectivo de auto-compactación en % (null si solo hay evento live). */
  umbral_pct: number | null;
  /** Fracción configurada 0..1 (null si solo hay evento live). */
  pct_compactar: number | null;
}

/** Edición manual del contenido propuesto de un cambio. */
export interface EdicionPlan {
  ruta: string;
  contenido: string;
}

/** Resultado de una acción de plan: propuesta resultante + resumen legible. */
export interface ResultadoPlan {
  plan: PlanVista;
  resultado: string;
}

/** Resultado de rebobinar: historial reconciliado + archivos del tramo. */
export interface ResultadoRebobinado {
  sesion: SesionAbierta;
  archivosTramo: string[];
}

/** Aviso visible encima del chat (error de turno o nota informativa). */
export interface AvisoVista {
  tipo: "error" | "info";
  texto: string;
}

/** [V100] Repositorio Git descubierto bajo el área activa (panel `Cambios`). */
export interface RepoGitVista {
  nombre: string;
  /** Identificador opaco del repo para el transporte (web: prefijo; Tauri: ruta). */
  ruta: string;
  prefijo: string;
}

/** [V100] Entrada del estado Git (`estado` = 2 primeros chars del porcelain). */
export interface EntradaGitVista {
  estado: string;
  ruta: string;
}

/** [V100] Estado Git de un repo (espejo de `EstadoGit` del core). */
export interface EstadoGitVista {
  aplicable: boolean;
  raiz: string | null;
  entradas: EntradaGitVista[];
  diff: string;
  truncado: boolean;
  mensaje: string | null;
  diff_unstaged: string | null;
  diff_staged: string | null;
  rama: string | null;
}

/** [V100] Listado de un directorio del workspace (árbol perezoso). */
export interface ListadoArchivos {
  ruta: string;
  entradas: EntradaBusqueda[];
  truncado: boolean;
  excluidas: string[];
}

/** [V100] Archivo leído para el visor con líneas. */
export interface ArchivoLeido {
  ruta: string;
  lineas: number;
  contenido: string;
}

/** [V100] Línea de una consola (transcript o evento en vivo). */
export interface LineaConsolaVista {
  flujo: FlujoConsola;
  linea: string;
}

/** [V100] Consola viva o archivada de la sesión (panel `Terminal`). */
export interface ConsolaVista {
  id: string;
  comando: string;
  viva: boolean;
  codigo: number | null;
  origen: "usuario" | "agente";
  lineas: LineaConsolaVista[];
}

/** Entrada del panel «meta»: uso del turno y del contexto. */
export interface MetaVista {
  provider: string | null;
  modelo: string | null;
  ocupacion: number | null;
  skills: number;
  herramientas: TelemetriaTool[];
  hallazgosSentinela: number;
}

/** [V101] Regla de comando de `[sentinela]` (glory-harness.toml). */
export interface ReglaSentinelaVista {
  binario: string;
  motivo: string;
  sugerencia: string;
}

/** [V101] Estado vigente de `[sentinela]` en la sesión. */
export interface SentinelaVista {
  habilitada: boolean;
  bloquear_comandos: boolean;
  analizar_escrituras: boolean;
  pre_done: boolean;
  max_tokens: number;
  bloquear_git_destructivo: boolean;
  bloquear_borrado_raiz: boolean;
  bloquear_pipas_shell: boolean;
  reglas: ReglaSentinelaVista[];
}

/** [V101] Regla de permiso persistida (`permisos.reglas`). */
export interface ReglaPermisoVista {
  categoria: string;
  patron: string;
  accion: string;
}

/** [V101] Hook externo previo a la compactación. */
export interface HookPreCompactVista {
  comando: string;
  args: string[];
  timeout_ms: number;
}

/** [V101] Servidor MCP declarado en `GLORY_MCP_CONFIG`. */
export interface ServidorMcpVista {
  nombre: string;
  comando: string;
  argumentos: string[];
}

/** [V101] Recuerdo del ámbito activo (`memoria_*`). */
export interface MemoriaVista {
  clave: string;
  contenido: string;
  usos: number;
}

/** [V101] Agregado del panel Ajustes (`GET/PATCH /ajustes`). */
export interface AjustesVista {
  workspace: string;
  sentinela: SentinelaVista;
  sentinela_origen: string;
  permisos: ReglaPermisoVista[];
  hooks: { pre_compact: HookPreCompactVista | null };
  mcp: ServidorMcpVista[];
  mcp_error: string | null;
  memorias: { ambito: string; total: number; entradas: MemoriaVista[] };
  meta: { texto: string | null };
}

/** [V101] Cambios aplicables desde el panel Ajustes. */
export interface ParcheAjustes {
  sentinela_habilitada?: boolean;
  quitar_permiso?: { categoria: string; patron: string };
}

/** [V107] Temas de la app (`24CA-2`): los 3 de WANDORI-OS y `opencode`. */
export type TemaVista = "opencode" | "claro" | "oscuro" | "analogico";

/** [V107] Comando personalizado del workspace (`.glory/comandos/*.md`). */
export interface ComandoPersonalizado {
  nombre: string;
  descripcion: string;
}
