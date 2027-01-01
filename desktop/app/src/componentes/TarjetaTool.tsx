import { For, Show } from "solid-js";
import type { ToolVista } from "../api/tipos";
import { lineasDiff, resumenDiff } from "../estado/diff";
import { Copiar } from "./Copiar";

const ETIQUETA_ESTADO: Record<ToolVista["estado"], string> = {
  iniciada: "en curso",
  ok: "ok",
  fallo: "fallo",
  aprobacion: "permiso",
};

export interface TarjetaToolProps {
  tool: ToolVista;
}

function SalidaTool(props: { salida: string }) {
  return (
    <details class="tarjeta-detalle tarjeta-salida">
      <summary>
        <span>salida</span>
        <Copiar texto={props.salida} etiqueta="Copiar" titulo="Copiar salida" clase="copiar-mini" />
      </summary>
      <pre class="bloque-codigo tarjeta-salida-cuerpo">{props.salida}</pre>
    </details>
  );
}

function DiffTool(props: { diff: string }) {
  return (
    <details class="tarjeta-detalle tarjeta-diff" open>
      <summary>
        <span>diff</span>
        <span class="tarjeta-diff-resumen">{resumenDiff(props.diff)}</span>
        <Copiar texto={props.diff} etiqueta="Copiar" titulo="Copiar diff" clase="copiar-mini" />
      </summary>
      <pre class="bloque-codigo bloque-diff">
        <For each={lineasDiff(props.diff)}>
          {(linea) => <span class={`diff-linea diff-${linea.clase}`}>{linea.texto}{"\n"}</span>}
        </For>
      </pre>
    </details>
  );
}

/** [V97] Tarjeta de tool (C1): argumentos, salida y diff desplegables. */
export function TarjetaTool(props: TarjetaToolProps) {
  return (
    <div class="tarjeta-tool" data-estado={props.tool.estado}>
      <div class="tarjeta-cabeza">
        <span class="tarjeta-estado">{ETIQUETA_ESTADO[props.tool.estado]}</span>
        <span class="tarjeta-tool-nombre">{props.tool.tool}</span>
        <span class="tarjeta-resumen">{props.tool.resumen}</span>
      </div>
      <Show when={props.tool.argumentos.length > 0}>
        <details class="tarjeta-detalle tarjeta-argumentos">
          <summary>
            <span>argumentos</span>
          </summary>
          <pre class="bloque-codigo">{props.tool.argumentos}</pre>
        </details>
      </Show>
      <Show when={props.tool.salida.length > 0}>
        <SalidaTool salida={props.tool.salida} />
      </Show>
      <Show when={props.tool.diff.length > 0}>
        <DiffTool diff={props.tool.diff} />
      </Show>
    </div>
  );
}
