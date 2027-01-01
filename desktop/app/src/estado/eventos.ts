import type { SetStoreFunction } from "solid-js/store";
import type {
  AgenteEvento,
  AprobacionVista,
  AvisoVista,
  MensajeVista,
  ToolVista,
} from "../api/tipos";
import type { EstadoApp } from "./estado";

export interface ContextoEventos {
  estado: EstadoApp;
  setEstado: SetStoreFunction<EstadoApp>;
  siguienteId: (prefijo: string) => string;
}

type Evento<T extends AgenteEvento["tipo"]> = Extract<AgenteEvento, { tipo: T }>;

const MAX_CONSOLA = 200;

function acotar(lineas: string[]): string[] {
  return lineas.length > MAX_CONSOLA ? lineas.slice(-MAX_CONSOLA) : lineas;
}

function formatearArgumentos(argumentos: Record<string, unknown>): string {
  const texto = JSON.stringify(argumentos, null, 2);
  return texto.length > 600 ? `${texto.slice(0, 600)}…` : texto;
}

function asegurarMensajeAgente(ctx: ContextoEventos): string {
  const lista = ctx.estado.mensajes;
  const ultimo = lista[lista.length - 1];
  if (ultimo !== undefined && ultimo.rol === "agente") return ultimo.id;
  const id = ctx.siguienteId("m");
  const nuevo: MensajeVista = { id, rol: "agente", texto: "", razonamiento: "", enCurso: true };
  ctx.setEstado("mensajes", (actuales) => [...actuales, nuevo]);
  return id;
}

function aplicarToken(ctx: ContextoEventos, texto: string): void {
  const id = asegurarMensajeAgente(ctx);
  ctx.setEstado("mensajes", (lista) =>
    lista.map((m) => (m.id === id && m.rol === "agente" ? { ...m, texto: m.texto + texto, enCurso: true } : m)),
  );
}

function aplicarRazonamiento(ctx: ContextoEventos, texto: string, delta: boolean): void {
  const id = asegurarMensajeAgente(ctx);
  ctx.setEstado("mensajes", (lista) =>
    lista.map((m) =>
      m.id === id && m.rol === "agente" ? { ...m, razonamiento: delta ? m.razonamiento + texto : texto } : m,
    ),
  );
}

function agregarTool(ctx: ContextoEventos, tool: Omit<ToolVista, "id">): void {
  const vista: ToolVista = { ...tool, id: ctx.siguienteId("tool") };
  ctx.setEstado("tools", (lista) => [...lista, vista]);
}

function ultimoIndice(lista: ToolVista[], condicion: (t: ToolVista) => boolean): number {
  for (let i = lista.length - 1; i >= 0; i -= 1) {
    const item = lista[i];
    if (item !== undefined && condicion(item)) return i;
  }
  return -1;
}

function actualizarTool(ctx: ContextoEventos, indice: number, cambio: Partial<ToolVista>): void {
  ctx.setEstado("tools", (lista) => lista.map((t, i) => (i === indice ? { ...t, ...cambio } : t)));
}

function cerrarTool(
  ctx: ContextoEventos,
  tool: string,
  estadoFinal: ToolVista["estado"],
  resumen: string,
  diff = "",
  salida = "",
): void {
  const indice = ultimoIndice(
    ctx.estado.tools,
    (t) => t.tool === tool && (t.estado === "iniciada" || t.estado === "aprobacion"),
  );
  if (indice < 0) {
    agregarTool(ctx, { tool, estado: estadoFinal, resumen, diff, salida, argumentos: "" });
    return;
  }
  actualizarTool(ctx, indice, { estado: estadoFinal, resumen, diff, salida });
}

function aplicarToolStart(ctx: ContextoEventos, evento: Evento<"tool_start">): void {
  agregarTool(ctx, {
    tool: evento.tool,
    estado: "iniciada",
    resumen: "",
    diff: "",
    salida: "",
    argumentos: formatearArgumentos(evento.argumentos),
  });
}

function aplicarPeticionAprobacion(ctx: ContextoEventos, evento: Evento<"peticion_aprobacion">): void {
  const argumentos = formatearArgumentos(evento.argumentos);
  const vista: AprobacionVista = {
    id: evento.id,
    tool: evento.tool,
    clasificacion: evento.clasificacion,
    argumentos,
    argumentosCrudos: evento.argumentos,
  };
  ctx.setEstado("aprobacion", vista);
  agregarTool(ctx, {
    tool: evento.tool,
    estado: "aprobacion",
    resumen: `pide permiso (${evento.clasificacion})`,
    diff: "",
    salida: "",
    argumentos,
  });
}

function aplicarPermisoDenegado(ctx: ContextoEventos, tool: string, motivo: string): void {
  ctx.setEstado("aprobacion", null);
  cerrarTool(ctx, tool, "fallo", `permiso denegado: ${motivo}`);
}

function aplicarSubagenteInicio(ctx: ContextoEventos, perfil: string, instruccion: string): void {
  agregarTool(ctx, {
    tool: `subagente:${perfil}`,
    estado: "iniciada",
    resumen: instruccion,
    diff: "",
    salida: "",
    argumentos: "",
  });
}

function aplicarSubagenteFin(ctx: ContextoEventos, resumen: string, ok: boolean, parcial: boolean): void {
  const indice = ultimoIndice(
    ctx.estado.tools,
    (t) => t.tool.startsWith("subagente:") && t.estado === "iniciada",
  );
  if (indice < 0) return;
  actualizarTool(ctx, indice, {
    estado: ok ? "ok" : "fallo",
    resumen: parcial ? `${resumen} (parcial)` : resumen,
  });
}

/** [V99] Desglose de contexto: ocupación + secciones (conserva el umbral). */
function aplicarContextoDetalle(ctx: ContextoEventos, evento: Evento<"contexto_detalle">): void {
  ctx.setEstado("ocupacion", evento.ocupacion_pct);
  ctx.setEstado("contexto", (actual) => ({
    max_ventana: evento.max_ventana,
    reserva_salida: evento.reserva_salida,
    system_instrucciones: evento.system_instrucciones,
    definiciones_tools: evento.definiciones_tools,
    mensajes: evento.mensajes,
    resultados_tools: evento.resultados_tools,
    total_entrada: evento.total_entrada,
    ocupacion_pct: evento.ocupacion_pct,
    umbral_pct: actual?.umbral_pct ?? null,
    pct_compactar: actual?.pct_compactar ?? null,
  }));
}

function aplicarUsage(ctx: ContextoEventos, evento: Evento<"usage">): void {
  ctx.setEstado("uso", {
    prompt: evento.tokens_prompt,
    completacion: evento.tokens_complecion,
    cache: ctx.estado.uso.cache,
    llamadas: ctx.estado.uso.llamadas + 1,
  });
  if (evento.ocupacion_pct !== undefined) ctx.setEstado("ocupacion", evento.ocupacion_pct);
  ctx.setEstado("meta", (m) => ({
    ...m,
    provider: evento.provider ?? m.provider,
    modelo: evento.modelo ?? m.modelo,
  }));
}

function aplicarTelemetria(ctx: ContextoEventos, evento: Evento<"telemetria">): void {
  ctx.setEstado("meta", (m) => ({
    ...m,
    herramientas: evento.herramientas,
    hallazgosSentinela: evento.sentinela_hallazgos,
  }));
}

function cerrarMensajeEnCurso(ctx: ContextoEventos): void {
  ctx.setEstado("mensajes", (lista) =>
    lista.map((m) => (m.rol === "agente" && m.enCurso ? { ...m, enCurso: false } : m)),
  );
}

function aplicarDone(ctx: ContextoEventos): void {
  ctx.setEstado("turnoActivo", false);
  ctx.setEstado("turnoId", null);
  ctx.setEstado("aprobacion", null);
  cerrarMensajeEnCurso(ctx);
}

function aplicarErrorTurno(ctx: ContextoEventos, mensaje: string): void {
  ctx.setEstado("turnoActivo", false);
  ctx.setEstado("turnoId", null);
  ctx.setEstado("aprobacion", null);
  ctx.setEstado("aviso", { tipo: "error", texto: mensaje });
  cerrarMensajeEnCurso(ctx);
}

function aplicarAviso(ctx: ContextoEventos, tipo: AvisoVista["tipo"], texto: string): void {
  ctx.setEstado("aviso", { tipo, texto });
}

function aplicarConsola(ctx: ContextoEventos, linea: string): void {
  ctx.setEstado("consola", (lineas) => acotar([...lineas, linea]));
}

function aplicarMetricas(ctx: ContextoEventos, evento: AgenteEvento): void {
  switch (evento.tipo) {
    case "usage":
      aplicarUsage(ctx, evento);
      break;
    case "usage_cache":
      ctx.setEstado("uso", "cache", evento.tokens_cache);
      break;
    case "contexto":
      ctx.setEstado("meta", (m) => ({ ...m, skills: evento.skills }));
      break;
    case "contexto_detalle":
      aplicarContextoDetalle(ctx, evento);
      break;
    case "telemetria":
      aplicarTelemetria(ctx, evento);
      break;
    case "tareas_actualizadas":
      ctx.setEstado("tareas", evento.items);
      break;
    case "mostrar_archivo":
      ctx.setEstado("archivo", { ruta: evento.ruta, descripcion: evento.descripcion });
      break;
    case "consola_inicio":
      aplicarConsola(ctx, `$ ${evento.comando}`);
      break;
    case "consola_chunk":
      aplicarConsola(ctx, evento.flujo === "stderr" ? `stderr: ${evento.linea}` : evento.linea);
      break;
    case "consola_fin": {
      const codigo = evento.codigo === null ? "señal" : String(evento.codigo);
      aplicarConsola(ctx, `— fin (código ${codigo})`);
      break;
    }
    case "meta_lograda":
      aplicarAviso(ctx, "info", `Meta lograda: ${evento.meta}`);
      break;
    case "meta_pausada_por_bloqueo":
      aplicarAviso(ctx, "info", `Meta pausada: ${evento.motivo}`);
      break;
    case "pregunta":
      aplicarAviso(ctx, "info", evento.texto);
      break;
    case "tool_navegador":
      aplicarAviso(ctx, "info", evento.descripcion);
      break;
    default:
      break;
  }
}

function aplicarFlujo(ctx: ContextoEventos, evento: AgenteEvento): void {
  switch (evento.tipo) {
    case "token":
      aplicarToken(ctx, evento.texto);
      break;
    case "razonamiento":
      aplicarRazonamiento(ctx, evento.texto, false);
      break;
    case "razonamiento_delta":
      aplicarRazonamiento(ctx, evento.texto, true);
      break;
    case "tool_start":
      aplicarToolStart(ctx, evento);
      break;
    case "tool_result":
      cerrarTool(
        ctx,
        evento.tool,
        evento.ok ? "ok" : "fallo",
        evento.resumen,
        evento.diff ?? "",
        evento.salida ?? "",
      );
      break;
    case "requiere_aprobacion":
      agregarTool(ctx, {
        tool: evento.tool,
        estado: "aprobacion",
        resumen: "requiere aprobación",
        diff: "",
        salida: "",
        argumentos: formatearArgumentos(evento.argumentos),
      });
      break;
    case "peticion_aprobacion":
      aplicarPeticionAprobacion(ctx, evento);
      break;
    case "permiso_denegado":
      aplicarPermisoDenegado(ctx, evento.tool, evento.motivo);
      break;
    case "subagente_inicio":
      aplicarSubagenteInicio(ctx, evento.perfil, evento.instruccion);
      break;
    case "subagente_fin":
      aplicarSubagenteFin(ctx, evento.resumen, evento.ok, evento.parcial);
      break;
    case "plan_propuesto":
      agregarTool(ctx, {
        tool: "plan",
        estado: "ok",
        resumen: `${evento.cambios} cambios: ${evento.resumen}`,
        diff: "",
        salida: "",
        argumentos: "",
      });
      break;
    case "error":
      aplicarErrorTurno(ctx, evento.mensaje);
      break;
    case "done":
      aplicarDone(ctx);
      break;
    default:
      aplicarMetricas(ctx, evento);
      break;
  }
}

/** Reduce un `AgenteEvento` del contrato al estado visible de la app. */
export function aplicarEvento(evento: AgenteEvento, ctx: ContextoEventos): void {
  aplicarFlujo(ctx, evento);
}
