import { For } from "solid-js";
import { estado } from "../../estado/tienda";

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

/** Panel `Meta`: uso del turno, contexto y tareas visibles (V98/V99). */
export function PanelMeta() {
  return (
    <div class="panel-datos" data-zona="meta">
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
    </div>
  );
}
