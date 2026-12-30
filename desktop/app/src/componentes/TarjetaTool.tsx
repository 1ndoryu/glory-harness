import { Show } from "solid-js";
import type { ToolVista } from "../api/tipos";

const ETIQUETA_ESTADO: Record<ToolVista["estado"], string> = {
  iniciada: "en curso",
  ok: "ok",
  fallo: "fallo",
  aprobacion: "permiso",
};

export interface TarjetaToolProps {
  tool: ToolVista;
}

export function TarjetaTool(props: TarjetaToolProps) {
  return (
    <div class="tarjeta-tool" data-estado={props.tool.estado}>
      <div class="tarjeta-cabeza">
        <span class="tarjeta-estado">{ETIQUETA_ESTADO[props.tool.estado]}</span>
        <span class="tarjeta-tool-nombre">{props.tool.tool}</span>
        <span class="tarjeta-resumen">{props.tool.resumen}</span>
      </div>
      <Show when={props.tool.argumentos.length > 0}>
        <details class="tarjeta-detalle">
          <summary>argumentos</summary>
          <pre class="bloque-codigo">{props.tool.argumentos}</pre>
        </details>
      </Show>
      <Show when={props.tool.diff.length > 0}>
        <pre class="bloque-codigo bloque-diff">{props.tool.diff}</pre>
      </Show>
    </div>
  );
}
