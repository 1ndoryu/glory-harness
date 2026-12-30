import { For } from "solid-js";
import type { ZonaMovil } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";

const ZONAS: Array<{ id: ZonaMovil; etiqueta: string }> = [
  { id: "lateral", etiqueta: "Sesiones" },
  { id: "chat", etiqueta: "Chat" },
  { id: "panel", etiqueta: "Panel" },
];

export function BarraMovil() {
  return (
    <nav class="barra-movil" aria-label="Zonas en móvil">
      <For each={ZONAS}>
        {(zona) => (
          <Boton variante="chip" activo={estado.zonaMovil === zona.id} onClick={() => acciones.cambiarZonaMovil(zona.id)}>
            {zona.etiqueta}
          </Boton>
        )}
      </For>
    </nav>
  );
}
