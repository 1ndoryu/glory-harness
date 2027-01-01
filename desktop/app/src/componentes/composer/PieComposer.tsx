import { Show } from "solid-js";
import type { ModoAgente } from "../../api/tipos";
import { acciones, estado } from "../../estado/tienda";
import { Boton } from "../Boton";
import { IconoTrazo } from "../../iconos/IconoTrazo";

const ETIQUETA_MODO: Record<ModoAgente, string> = {
  plan: "plan",
  predeterminado: "predeterminado",
  autonomo: "autónomo",
};

function etiquetaModelo(): string {
  const provider = estado.seleccion?.provider ?? estado.meta.provider;
  const modelo = estado.seleccion?.modelo ?? estado.meta.modelo;
  const partes = [provider, modelo].filter((x) => x !== null);
  return partes.length === 0 ? "modelo auto" : partes.join("/");
}

function etiquetaRazonamiento(): string {
  const nivel = estado.seleccion?.razonamiento;
  return nivel === null || nivel === undefined ? "auto" : nivel;
}

function etiquetaCtx(): string {
  return estado.ocupacion === null ? "ctx —" : "ctx " + Math.round(estado.ocupacion) + "%";
}

export interface PieComposerProps {
  puedeEnviar: boolean;
  onEnviar: () => void;
}

/** Pie del composer: modo, modelo/razonamiento, contexto, compactar y envío. */
export function PieComposer(props: PieComposerProps) {
  const etiquetaEnviar = () =>
    estado.tema === "opencode" ? <IconoTrazo nombre="enviar" tamano={16} /> : "Enviar";
  return (
    <div class="composer-pie">
      <div class="composer-barra">
        <Boton variante="chip" titulo="Tab para cambiar el modo" onClick={() => void acciones.ciclarModo()}>
          modo: {ETIQUETA_MODO[estado.modo]}
        </Boton>
        <Boton
          variante="chip"
          activo={estado.selectorModeloAbierto}
          titulo="Elegir modelo y razonamiento"
          onClick={() => acciones.alternarSelectorModelo()}
        >
          {etiquetaModelo()} · rz {etiquetaRazonamiento()}
        </Boton>
        <Boton
          variante="chip"
          activo={estado.contextoAbierto}
          titulo="Ocupación del contexto: ver desglose (/context)"
          onClick={() => void acciones.alternarContexto()}
        >
          {etiquetaCtx()}
        </Boton>
        <Boton
          variante="chip"
          deshabilitado={estado.turnoActivo || estado.sesionActivaId === null}
          titulo="Compactar el contexto de la sesión"
          onClick={() => void acciones.compactar()}
        >
          Compactar
        </Boton>
      </div>
      <div class="composer-acciones">
        <Show when={estado.turnoActivo}>
          <Boton variante="peligro" titulo="Detener turno (Esc)" onClick={() => void acciones.cancelar()}>
            Detener
          </Boton>
        </Show>
        <Boton
          variante="primario"
          titulo={estado.turnoActivo ? "Encolar: se envía al terminar el turno actual" : "Enviar"}
          deshabilitado={!props.puedeEnviar}
          onClick={props.onEnviar}
        >
          <Show when={estado.turnoActivo} fallback={etiquetaEnviar()}>
            Encolar
          </Show>
        </Boton>
      </div>
    </div>
  );
}
