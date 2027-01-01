import { For } from "solid-js";

/**
 * Iconos de trazo para el tema `opencode` (24CA-2 F3b-2): SVG lineal de 16 px
 * con `stroke: currentColor` y trazo 1.5, como los iconos de opencode. Cada
 * entrada es la lista de `d` de sus trazos (los círculos van como arcos).
 */
export type NombreTrazo =
  | "mas"
  | "buscar"
  | "ajustes"
  | "ayuda"
  | "panel"
  | "rama"
  | "enviar"
  | "parar"
  | "check"
  | "equis"
  | "chevron"
  | "terminal"
  | "archivo"
  | "carpeta"
  | "ordenar"
  | "fijar"
  | "agarre"
  | "etiqueta"
  | "dividir";

const TRAZOS: Record<NombreTrazo, readonly string[]> = {
  mas: ["M8 3.2v9.6", "M3.2 8h9.6"],
  buscar: ["M6.8 2.6a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4Z", "M9.9 9.9l3.3 3.3"],
  ajustes: ["M2.5 4.5h11", "M2.5 11.5h11", "M5.5 2.8v3.4", "M10.5 9.8v3.4"],
  ayuda: [
    "M8 2.2a5.8 5.8 0 1 0 0 11.6A5.8 5.8 0 0 0 8 2.2Z",
    "M6.2 6.3a1.9 1.9 0 1 1 2.8 1.6c-.6.4-1 .8-1 1.5",
    "M8 11.6v.1",
  ],
  panel: ["M3.5 3.2h9a1 1 0 0 1 1 1v7.6a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1V4.2a1 1 0 0 1 1-1Z", "M10 3.2v9.6"],
  rama: [
    "M4 2.4a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 0 0 0-2.6Z",
    "M4 11a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 0 0 0-2.6Z",
    "M11.6 2.4a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 0 0 0-2.6Z",
    "M4 5v6",
    "M11.6 5v1.4a2.4 2.4 0 0 1-2.4 2.4H4.9",
  ],
  enviar: ["M8 12.8V3.4", "M4 7.4l4-4 4 4"],
  parar: ["M4.6 4.6h6.8v6.8H4.6z"],
  check: ["M3.4 8.4l3 3 6.2-6.8"],
  equis: ["M4 4l8 8", "M12 4l-8 8"],
  chevron: ["M6 3.6L10.4 8 6 12.4"],
  terminal: ["M2.6 4.4l3.6 3.6-3.6 3.6", "M8 11.6h5.4"],
  archivo: ["M4 2.2h5l3 3v8.6H4z", "M9 2.2v3h3"],
  carpeta: ["M2.4 4.4a1 1 0 0 1 1-1h3.1l1.5 1.5h4.6a1 1 0 0 1 1 1v6.7a1 1 0 0 1-1 1h-9.2a1 1 0 0 1-1-1z"],
  ordenar: ["M2.8 4.4h10.4", "M2.8 8h7", "M2.8 11.6h3.6"],
  fijar: ["M6.2 2.8h3.6v3.4l1.7 1.6v.8H4.5v-.8l1.7-1.6z", "M8 8.6v4.6"],
  agarre: ["M6 4.4h.01", "M10 4.4h.01", "M6 8h.01", "M10 8h.01", "M6 11.6h.01", "M10 11.6h.01"],
  etiqueta: ["M2.6 2.6h4.6l6.2 6.2-4.6 4.6-6.2-6.2z", "M5.1 5.1h.01"],
  dividir: ["M3.2 3.2h9.6v9.6H3.2z", "M8 3.2v9.6"],
};

export interface IconoTrazoProps {
  nombre: NombreTrazo;
  tamano?: number;
  clase?: string;
}

export function IconoTrazo(props: IconoTrazoProps) {
  const tamano = (): number => props.tamano ?? 16;
  return (
    <svg
      class={props.clase}
      viewBox="0 0 16 16"
      width={tamano()}
      height={tamano()}
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <For each={TRAZOS[props.nombre]}>{(d) => <path d={d} />}</For>
    </svg>
  );
}
