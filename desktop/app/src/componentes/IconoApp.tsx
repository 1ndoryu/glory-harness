import { Show } from "solid-js";
import { estado } from "../estado/tienda";
import { Icono } from "../iconos/Icono";
import { IconoTrazo, type NombreTrazo } from "../iconos/IconoTrazo";

export interface IconoAppProps {
  /** Icono lineal del tema `opencode`. */
  trazo: NombreTrazo;
  /** Icono Mac 1-Bit de WANDORI-OS; sin él no se dibuja nada en esos temas. */
  mac?: string;
  tamano?: number;
  clase?: string;
}

/** Elige el icono según el tema activo: trazo en `opencode`, Mac 1-Bit en WANDORI-OS. */
export function IconoApp(props: IconoAppProps) {
  return (
    <Show
      when={estado.tema === "opencode"}
      fallback={
        <Show when={props.mac !== undefined}>
          <Icono nombre={props.mac ?? ""} tamano={props.tamano} clase={props.clase} />
        </Show>
      }
    >
      <IconoTrazo nombre={props.trazo} tamano={props.tamano} clase={props.clase} />
    </Show>
  );
}
