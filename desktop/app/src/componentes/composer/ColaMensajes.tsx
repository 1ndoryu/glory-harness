import { For, Show } from "solid-js";
import { Boton } from "../Boton";

export interface ColaMensajesProps {
  items: string[];
  turnoActivo: boolean;
  onQuitar: (indice: number) => void;
  onEditar: (indice: number) => void;
  onAhora: (indice: number) => void;
}

/** [V99] Cola de mensajes pendientes mientras el turno actual corre. */
export function ColaMensajes(props: ColaMensajesProps) {
  return (
    <div class="cola-mensajes" aria-label="Mensajes en cola">
      <span class="cola-titulo">
        {props.items.length} en cola{props.turnoActivo ? " · se envían al terminar el turno" : ""}
      </span>
      <ul class="cola-lista">
        <For each={props.items}>
          {(item, indice) => (
            <li class="cola-item">
              <span class="cola-texto">{item}</span>
              <span class="cola-acciones">
                <Show when={props.turnoActivo}>
                  <Boton
                    variante="chip"
                    titulo="Interrumpir el turno actual y enviar este mensaje"
                    onClick={() => props.onAhora(indice())}
                  >
                    Enviar ahora
                  </Boton>
                </Show>
                <Boton
                  variante="chip"
                  titulo="Llevar al composer para editar"
                  onClick={() => props.onEditar(indice())}
                >
                  Editar
                </Boton>
                <Boton variante="chip" titulo="Quitar de la cola" onClick={() => props.onQuitar(indice())}>
                  Quitar
                </Boton>
              </span>
            </li>
          )}
        </For>
      </ul>
    </div>
  );
}
