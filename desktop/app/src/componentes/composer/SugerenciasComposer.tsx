import { For } from "solid-js";
import { Boton } from "../Boton";

export interface OpcionSugerencia {
  id: string;
  etiqueta: string;
  detalle: string;
}

export interface SugerenciasComposerProps {
  titulo: string;
  opciones: OpcionSugerencia[];
  activo: number;
  onElegir: (indice: number) => void;
}

/** Lista flotante de sugerencias del composer (`/` comandos y `@` archivos). */
export function SugerenciasComposer(props: SugerenciasComposerProps) {
  return (
    <div class="sugerencias" role="listbox" aria-label={props.titulo}>
      <span class="sugerencias-titulo">{props.titulo}</span>
      <For each={props.opciones}>
        {(opcion, indice) => (
          <Boton
            variante="fila"
            activo={indice() === props.activo}
            onClick={() => props.onElegir(indice())}
          >
            <span class="fila-nombre">{opcion.etiqueta}</span>
            <span class="fila-detalle">{opcion.detalle}</span>
          </Boton>
        )}
      </For>
    </div>
  );
}
