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
  clase?: string;
  /** Atributos extra para el `<button>` (p. ej. `data-*` o `aria-label`). */
  atributos?: Record<string, string>;
  onClick?: (evento: MouseEvent) => void;
  onPointerDown?: (evento: PointerEvent) => void;
  onKeyDown?: (evento: KeyboardEvent) => void;
  children: JSX.Element;
}

/** Único dueño de `<button>`: variantes, estado activo y foco visible. */
export function Boton(props: BotonProps) {
  const clase = ["boton", CLASE_VARIANTE[props.variante ?? "secundario"], props.clase ?? ""]
    .filter((c) => c.length > 0)
    .join(" ");
  return (
    <button
      type="button"
      class={clase}
      data-activo={props.activo === true ? "si" : "no"}
      disabled={props.deshabilitado === true}
      title={props.titulo}
      {...props.atributos}
      onClick={(evento) => props.onClick?.(evento)}
      onPointerDown={(evento) => props.onPointerDown?.(evento)}
      onKeyDown={(evento) => props.onKeyDown?.(evento)}
    >
      {props.children}
    </button>
  );
}
