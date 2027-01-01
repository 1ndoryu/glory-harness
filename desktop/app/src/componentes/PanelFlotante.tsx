import type { JSX } from "solid-js";

export interface PanelFlotanteProps {
  clase: string;
  etiqueta: string;
  children: JSX.Element;
}

/**
 * [V99] Único dueño del panel flotante anclado al composer (`role="dialog"`):
 * lo usan el selector de modelo y el panel `/context`.
 */
export function PanelFlotante(props: PanelFlotanteProps) {
  return (
    <div class={props.clase} role="dialog" aria-label={props.etiqueta}>
      {props.children}
    </div>
  );
}
