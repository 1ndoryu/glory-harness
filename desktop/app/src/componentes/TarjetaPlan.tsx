import { createSignal, For, Show } from "solid-js";
import type { AccionPlan, PlanCambioVista, PlanVista } from "../api/tipos";
import { lineasDiff, resumenDiff } from "../estado/diff";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { Copiar } from "./Copiar";

export interface TarjetaPlanProps {
  plan: PlanVista;
  onAccion: (accion: AccionPlan) => void;
  onEditar: (ruta: string, contenido: string) => void;
}

interface CambioPlanProps {
  cambio: PlanCambioVista;
  pendiente: boolean;
  onEditar: (ruta: string, contenido: string) => void;
}

/** Un cambio propuesto: diff desplegable y edición del contenido nuevo. */
function CambioPlan(props: CambioPlanProps) {
  const [editando, setEditando] = createSignal(false);
  const [contenido, setContenido] = createSignal("");
  const abrirEdicion = (): void => {
    setContenido(props.cambio.despues);
    setEditando(true);
  };
  const guardar = (): void => {
    props.onEditar(props.cambio.ruta, contenido());
    setEditando(false);
  };
  return (
    <details class="plan-cambio" open>
      <summary>
        <span class="plan-ruta">{props.cambio.ruta}</span>
        <span class="tarjeta-diff-resumen">{resumenDiff(props.cambio.diff)}</span>
        <Copiar
          texto={props.cambio.despues}
          etiqueta="Copiar"
          titulo="Copiar contenido propuesto"
          clase="copiar-mini"
        />
      </summary>
      <pre class="bloque-codigo bloque-diff">
        <For each={lineasDiff(props.cambio.diff)}>
          {(linea) => (
            <span class={`diff-linea diff-${linea.clase}`}>
              {linea.texto}
              {"\n"}
            </span>
          )}
        </For>
      </pre>
      <Show when={props.pendiente && !editando()}>
        <div class="plan-cambio-acciones">
          <Boton
            variante="fantasma"
            clase="copiar copiar-mini"
            titulo="Editar el contenido propuesto antes de aplicar"
            atributos={{ "data-accion": "editar-cambio-plan", "data-ruta": props.cambio.ruta }}
            onClick={abrirEdicion}
          >
            Editar propuesta
          </Boton>
        </div>
      </Show>
      <Show when={editando()}>
        <div class="plan-editor">
          <AreaTexto
            valor={contenido()}
            onCambio={setContenido}
            placeholder="Contenido propuesto (Shift+Enter para salto de línea)"
            filas={6}
            etiqueta={`Editar ${props.cambio.ruta}`}
            clase="area-texto plan-editor-texto"
            dataRol="plan-editor"
          />
          <div class="plan-editor-acciones">
            <Boton variante="primario" titulo="Guardar el cambio editado" onClick={guardar}>
              Guardar cambio
            </Boton>
            <Boton variante="fantasma" titulo="Descartar la edición" onClick={() => setEditando(false)}>
              Cancelar
            </Boton>
          </div>
        </div>
      </Show>
    </details>
  );
}

/** [V98] Tarjeta de Plan Mode: revisar, editar, aplicar, descartar o deshacer. */
export function TarjetaPlan(props: TarjetaPlanProps) {
  const pendiente = (): boolean => !props.plan.aplicado;
  const total = (): number => props.plan.cambios.length;
  return (
    <div class="plan" data-aplicado={props.plan.aplicado ? "si" : "no"}>
      <div class="plan-cabeza">
        <span class="plan-titulo">Plan propuesto</span>
        <span class="plan-conteo">{total()} cambio(s)</span>
        <span class="plan-estado">{props.plan.aplicado ? "aplicado" : "pendiente de revisar"}</span>
      </div>
      <div class="plan-cambios">
        <For each={props.plan.cambios}>
          {(cambio) => (
            <CambioPlan cambio={cambio} pendiente={pendiente()} onEditar={props.onEditar} />
          )}
        </For>
      </div>
      <div class="plan-acciones">
        <Show
          when={pendiente()}
          fallback={
            <>
              <Boton
                variante="secundario"
                titulo="Deshacer los archivos aplicados (checkpoint)"
                onClick={() => props.onAccion("deshacer")}
              >
                Deshacer cambios
              </Boton>
              <Boton variante="fantasma" titulo="Quitar la tarjeta" onClick={() => props.onAccion("descartar")}>
                Cerrar
              </Boton>
            </>
          }
        >
          <Boton
            variante="primario"
            titulo="Aplicar todos los cambios de la propuesta"
            atributos={{ "data-accion": "aplicar-plan" }}
            onClick={() => props.onAccion("aplicar")}
          >
            Aplicar plan
          </Boton>
          <Boton
            variante="secundario"
            titulo="Descartar la propuesta sin aplicar"
            atributos={{ "data-accion": "descartar-plan" }}
            onClick={() => props.onAccion("descartar")}
          >
            Descartar
          </Boton>
        </Show>
      </div>
    </div>
  );
}
