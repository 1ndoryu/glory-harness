import { createSignal, Show } from "solid-js";
import type { AprobacionVista, DecisionAprobacion } from "../api/tipos";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { PrevioAprobacion } from "./PrevioAprobacion";

export interface TarjetaAprobacionProps {
  aprobacion: AprobacionVista;
  onResponder: (decision: DecisionAprobacion, nota?: string) => void;
}

/**
 * [V98] Tarjeta de permiso con preview (comando, parche o escritura) y
 * reglas: una vez (y), esta sesión (s), siempre (a) o rechazar (n), con nota
 * opcional para el agente.
 */
export function TarjetaAprobacion(props: TarjetaAprobacionProps) {
  const [nota, setNota] = createSignal("");
  const [notaAbierta, setNotaAbierta] = createSignal(false);
  const responder = (decision: DecisionAprobacion, conNota = false) => {
    const limpia = conNota ? nota().trim() : "";
    props.onResponder(decision, limpia.length > 0 ? limpia : undefined);
  };
  return (
    <div class="aprobacion">
      <div class="aprobacion-cabeza">
        <span class="aprobacion-titulo">Permiso requerido</span>
        <span class="aprobacion-tool">{props.aprobacion.tool}</span>
        <span class="aprobacion-clase">{props.aprobacion.clasificacion}</span>
      </div>
      <PrevioAprobacion
        tool={props.aprobacion.tool}
        argumentos={props.aprobacion.argumentosCrudos}
        respaldo={props.aprobacion.argumentos}
      />
      <div class="aprobacion-acciones">
        <Boton variante="primario" titulo="Permitir esta vez (y)" onClick={() => responder("permitir")}>
          Permitir (y)
        </Boton>
        <Boton
          variante="secundario"
          titulo="Permitir en esta sesión (s)"
          onClick={() => responder("permitir_sesion")}
        >
          Esta sesión (s)
        </Boton>
        <Boton
          variante="secundario"
          titulo="Permitir siempre (a)"
          onClick={() => responder("permitir_siempre")}
        >
          Siempre (a)
        </Boton>
        <Boton variante="peligro" titulo="Rechazar (n)" onClick={() => responder("rechazar")}>
          Rechazar (n)
        </Boton>
        <Boton
          variante="fantasma"
          titulo="Rechazar explicando qué corregir"
          atributos={{ "data-accion": "nota-aprobacion" }}
          onClick={() => setNotaAbierta(!notaAbierta())}
        >
          Rechazar con nota…
        </Boton>
      </div>
      <Show when={notaAbierta()}>
        <div class="aprobacion-nota">
          <AreaTexto
            valor={nota()}
            onCambio={setNota}
            onSubmit={() => responder("rechazar", true)}
            placeholder="Explica qué corregir; se le entrega al agente (Enter envía)"
            filas={2}
            etiqueta="Nota de rechazo"
            clase="area-texto aprobacion-nota-texto"
            dataRol="nota-aprobacion"
          />
          <Boton
            variante="peligro"
            titulo="Rechazar con esta nota"
            deshabilitado={nota().trim().length === 0}
            onClick={() => responder("rechazar", true)}
          >
            Enviar rechazo
          </Boton>
        </div>
      </Show>
    </div>
  );
}
