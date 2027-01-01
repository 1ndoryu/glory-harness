import { For, Show } from "solid-js";
import type { ZonaPanel } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";
import { PanelArchivos } from "./panel/PanelArchivos";
import { PanelCambios } from "./panel/PanelCambios";
import { PanelMeta } from "./panel/PanelMeta";
import { PanelTareas } from "./panel/PanelTareas";
import { PanelTerminal } from "./panel/PanelTerminal";

const ZONAS: Array<{ id: ZonaPanel; etiqueta: string }> = [
  { id: "cambios", etiqueta: "Cambios" },
  { id: "archivos", etiqueta: "Archivos" },
  { id: "terminal", etiqueta: "Terminal" },
  { id: "tareas", etiqueta: "Tareas" },
  { id: "meta", etiqueta: "Meta" },
];

export interface PanelLateralProps {
  /** [V100] `principal` o `secundario` (dos paneles en paralelo). */
  slot: "principal" | "secundario";
}

function zonaActiva(slot: PanelLateralProps["slot"]): ZonaPanel {
  return slot === "principal" ? estado.zonaPanel : estado.zonaPanelSecundaria;
}

function cambiarZona(slot: PanelLateralProps["slot"], zona: ZonaPanel): void {
  if (slot === "principal") acciones.cambiarZonaPanel(zona);
  else acciones.cambiarZonaPanelSecundaria(zona);
}

function CuerpoPanel(props: { zona: ZonaPanel }) {
  return (
    <>
      <Show when={props.zona === "cambios"}>
        <PanelCambios />
      </Show>
      <Show when={props.zona === "archivos"}>
        <PanelArchivos />
      </Show>
      <Show when={props.zona === "terminal"}>
        <PanelTerminal />
      </Show>
      <Show when={props.zona === "tareas"}>
        <PanelTareas />
      </Show>
      <Show when={props.zona === "meta"}>
        <PanelMeta />
      </Show>
    </>
  );
}

/** Panel derecho de la sesión: pestañas por zona y cuerpo según la zona activa. */
export function PanelLateral(props: PanelLateralProps) {
  const esPrincipal = (): boolean => props.slot === "principal";
  const zona = (): ZonaPanel => zonaActiva(props.slot);
  return (
    <aside
      class="panel-lateral"
      data-panel-slot={props.slot}
      aria-label={esPrincipal() ? "Panel de la sesión" : "Segundo panel de la sesión"}
    >
      <header class="panel-cabeza">
        <div class="panel-tabs">
          <For each={ZONAS}>
            {(item) => (
              <Boton
                variante="chip"
                activo={zona() === item.id}
                onClick={() => cambiarZona(props.slot, item.id)}
              >
                {item.etiqueta}
              </Boton>
            )}
          </For>
        </div>
        <Show
          when={esPrincipal()}
          fallback={
            <Boton variante="fantasma" titulo="Cerrar el segundo panel" onClick={() => acciones.cerrarPanelSecundario()}>
              ×
            </Boton>
          }
        >
          <div class="panel-controles">
            <Boton
              variante="chip"
              activo={estado.panelSecundarioAbierto}
              titulo="Abrir o cerrar el segundo panel en paralelo"
              onClick={() => acciones.alternarPanelSecundario()}
            >
              dividir
            </Boton>
            <Boton variante="fantasma" titulo="Cerrar panel" onClick={() => acciones.cerrarPanel()}>
              ×
            </Boton>
          </div>
        </Show>
      </header>
      <div class="panel-cuerpo">
        <CuerpoPanel zona={zona()} />
      </div>
    </aside>
  );
}
