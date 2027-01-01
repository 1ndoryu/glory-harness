import { For } from "solid-js";
import type { ToolVista } from "../../api/tipos";
import { estado } from "../../estado/tienda";

function subagentes(): ToolVista[] {
  return estado.tools.filter((t) => t.tool.startsWith("subagente:"));
}

function estadoSubagente(tool: ToolVista): "en_curso" | "completada" | "pendiente" {
  if (tool.estado === "iniciada") return "en_curso";
  return tool.estado === "ok" ? "completada" : "pendiente";
}

function etiquetaSubagente(tool: ToolVista): string {
  const perfil = tool.tool.replace("subagente:", "");
  const estado = tool.estado === "iniciada" ? "en curso" : tool.estado === "ok" ? "ok" : "fallo";
  return `${perfil} · ${estado}`;
}

/** [V100] Panel `Tareas`: subagentes del turno y lista `todo` en vivo. */
export function PanelTareas() {
  const completadas = (): number => estado.tareas.filter((t) => t.estado === "completada").length;
  return (
    <div class="panel-datos" data-zona="tareas">
      <div class="panel-fila">
        <span class="panel-etiqueta">subagentes</span>
        <span class="texto-tenue">{subagentes().length} en el turno</span>
      </div>
      <For
        each={subagentes()}
        fallback={<p class="texto-tenue">Sin subagentes en este turno.</p>}
      >
        {(tool) => (
          <div class="tarea" data-estado={estadoSubagente(tool)}>
            <span class="tarea-texto">{etiquetaSubagente(tool)}</span>
            <span class="texto-tenue">{tool.resumen}</span>
          </div>
        )}
      </For>
      <div class="panel-fila">
        <span class="panel-etiqueta">tareas (todo)</span>
        <span class="texto-tenue">
          {completadas()}/{estado.tareas.length}
        </span>
      </div>
      <For each={estado.tareas} fallback={<p class="texto-tenue">Sin tareas visibles.</p>}>
        {(tarea) => (
          <div class="tarea" data-estado={tarea.estado}>
            <span class="tarea-texto">{tarea.texto}</span>
            <span class="texto-tenue">{tarea.estado.replace("_", " ")}</span>
          </div>
        )}
      </For>
    </div>
  );
}
