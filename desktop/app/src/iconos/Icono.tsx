import { For, Show } from "solid-js";
import { iconosMac1Bit, type IconoMac1Bit, type VarianteMac1Bit } from "./mac1bit-data";
import { ICONOS_PROPIOS } from "./propios";

/**
 * Icono Mac 1-Bit de WANDORI-OS (24CA-1 F3a): dibuja los rectángulos de fondo
 * (`--sistema-superficie`) y tinta (`currentColor`) del catálogo portado, en su
 * variante v16 (<= 24 px) o v24 (> 24 px). Sin DOM imperativo: solo SVG Solid.
 */
export interface IconoProps {
  /** Nombre del catálogo (`Sun`, `Moon`, `Folder`…) o de los propios (`Terminal`, `Navegador`, `Task`). */
  nombre: string;
  tamano?: number;
  clase?: string;
}

function datosDe(nombre: string): IconoMac1Bit | undefined {
  const catalogo = iconosMac1Bit as Readonly<Record<string, IconoMac1Bit>>;
  return catalogo[nombre] ?? ICONOS_PROPIOS[nombre];
}

function varianteDe(datos: IconoMac1Bit, tamano: number): VarianteMac1Bit {
  return tamano > 24 ? datos.v24 : datos.v16;
}

function rectangulos(capas: readonly (readonly [number, number, number, number])[], relleno: string) {
  return (
    <For each={capas}>
      {(r) => <rect x={r[0]} y={r[1]} width={r[2]} height={r[3]} fill={relleno} />}
    </For>
  );
}

export function Icono(props: IconoProps) {
  const tamano = (): number => props.tamano ?? 16;
  const lado = (): number => (tamano() > 24 ? 24 : 16);
  return (
    <Show when={datosDe(props.nombre)}>
      {(datos) => (
        <svg
          class={props.clase}
          viewBox={`0 0 ${lado()} ${lado()}`}
          width={tamano()}
          height={tamano()}
          shape-rendering="geometricPrecision"
          aria-hidden="true"
        >
          {rectangulos(varianteDe(datos(), tamano()).fondo, "var(--sistema-superficie)")}
          {rectangulos(varianteDe(datos(), tamano()).tinta, "currentColor")}
        </svg>
      )}
    </Show>
  );
}
