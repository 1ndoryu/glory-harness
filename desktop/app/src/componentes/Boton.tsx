import type { JSX } from "solid-js";

export type VarianteBoton = "primario" | "secundario" | "fantasma" | "peligro" | "fila" | "chip" | "icono";

const CLASE_VARIANTE: Record<VarianteBoton, string> = {
  primario: "boton-primario",
  secundario: "boton-secundario",
  fantasma: "boton-fantasma",
  peligro: "boton-peligro",
  fila: "boton-fila",
  chip: "boton-chip",
  icono: "boton-icono",
};

export interface BotonProps {
  variante?: VarianteBoton;
  activo?: boolean;
  deshabilitado?: boolean;
  titulo?: string;
  onClick?: () => void;
  children: JSX.Element;
}

/** Único dueño de `<button>`: variantes, estado activo y foco visible. */
export function Boton(props: BotonProps) {
  const clase = ["boton", CLASE_VARIANTE[props.variante ?? "secundario"]].join(" ");
  return (
    <button
      type="button"
      class={clase}
      data-activo={props.activo === true ? "si" : "no"}
      disabled={props.deshabilitado === true}
      title={props.titulo}
      onClick={() => props.onClick?.()}
    >
      {props.children}
    </button>
  );
}
