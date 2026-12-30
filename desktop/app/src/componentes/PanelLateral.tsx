import { For, Show } from "solid-js";
import type { ZonaPanel } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";

const ZONAS: Array<{ id: ZonaPanel; etiqueta: string }> = [
  { id: "cambios", etiqueta: "Cambios" },
  { id: "archivos", etiqueta: "Archivos" },
  { id: "terminal", etiqueta: "Terminal" },
  { id: "meta", etiqueta: "Meta" },
];

function herramientasConDiff() {
  return estado.tools.filter((t) => t.diff.length > 0);
}

function herramientasConArchivo() {
  return estado.tools.filter((t) => t.argumentos.includes('"ruta"'));
}

function resumenMeta(): string[] {
  const { provider, modelo, skills, hallazgosSentinela } = estado.meta;
  const ocupacion = estado.ocupacion === null ? "—" : `${Math.round(estado.ocupacion)}%`;
  return [
    `proveedor: ${provider ?? "—"}`,
    `modelo: ${modelo ?? "—"}`,
    `ocupación: ${ocupacion}`,
    `skills: ${skills}`,
    `hallazgos sentinela: ${hallazgosSentinela}`,
    `prompt: ${estado.uso.prompt}`,
    `completación: ${estado.uso.completacion}`,
    `caché: ${estado.uso.cache}`,
    `llamadas: ${estado.uso.llamadas}`,
  ];
}

export function PanelLateral() {
  return (
    <aside class="panel-lateral" aria-label="Panel de la sesión">
      <header class="panel-cabeza">
        <div class="panel-tabs">
          <For each={ZONAS}>
            {(zona) => (
              <Boton
                variante="chip"
                activo={estado.zonaPanel === zona.id}
                onClick={() => acciones.cambiarZonaPanel(zona.id)}
              >
                {zona.etiqueta}
              </Boton>
            )}
          </For>
        </div>
        <Boton variante="fantasma" titulo="Cerrar panel" onClick={() => acciones.cerrarPanel()}>
          ×
        </Boton>
      </header>
      <div class="panel-cuerpo">
        <Show when={estado.zonaPanel === "cambios"}>
          <For each={herramientasConDiff()} fallback={<p class="texto-tenue">Sin cambios todavía.</p>}>
            {(tool) => (
              <div class="panel-entrada">
                <span class="panel-titulo">{tool.tool}</span>
                <pre class="bloque-codigo bloque-diff">{tool.diff}</pre>
              </div>
            )}
          </For>
        </Show>
        <Show when={estado.zonaPanel === "archivos"}>
          <Show when={estado.archivo !== null}>
            <div class="panel-entrada">
              <span class="panel-titulo">{estado.archivo?.ruta}</span>
              <span class="texto-tenue">{estado.archivo?.descripcion}</span>
            </div>
          </Show>
          <For each={herramientasConArchivo()} fallback={<p class="texto-tenue">Sin archivos tocados.</p>}>
            {(tool) => (
              <div class="panel-entrada">
                <span class="panel-titulo">{tool.tool}</span>
                <pre class="bloque-codigo">{tool.argumentos}</pre>
              </div>
            )}
          </For>
        </Show>
        <Show when={estado.zonaPanel === "terminal"}>
          <Show when={estado.consola.length > 0} fallback={<p class="texto-tenue">Sin salida de consola.</p>}>
            <pre class="bloque-codigo consola">{estado.consola.join("\n")}</pre>
          </Show>
        </Show>
        <Show when={estado.zonaPanel === "meta"}>
          <div class="meta-lista">
            <For each={resumenMeta()}>{(linea) => <span class="meta-linea">{linea}</span>}</For>
          </div>
          <For each={estado.tareas} fallback={<p class="texto-tenue">Sin tareas visibles.</p>}>
            {(tarea) => (
              <div class="tarea" data-estado={tarea.estado}>
                <span class="tarea-texto">{tarea.texto}</span>
              </div>
            )}
          </For>
        </Show>
      </div>
    </aside>
  );
}
