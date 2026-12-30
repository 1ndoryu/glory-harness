import { createSignal, Show } from "solid-js";
import type { ModoAgente } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { SelectorModelo } from "./SelectorModelo";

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

export function Composer() {
  const [texto, setTexto] = createSignal("");
  const enviar = () => {
    const valor = texto().trim();
    if (valor.length === 0 || estado.turnoActivo) return;
    setTexto("");
    void acciones.enviar(valor);
  };
  return (
    <footer class="composer">
      <Show when={estado.selectorModeloAbierto}>
        <SelectorModelo />
      </Show>
      <AreaTexto
        valor={texto()}
        onCambio={setTexto}
        onSubmit={enviar}
        placeholder="Pide algo… (Enter envía, Shift+Enter salto de línea)"
        filas={3}
        etiqueta="Mensaje para el agente"
        dataRol="composer"
      />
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
          <span class="texto-tenue">{etiquetaCtx()}</span>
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
            deshabilitado={texto().trim().length === 0 || estado.turnoActivo}
            onClick={enviar}
          >
            Enviar
          </Boton>
        </div>
      </div>
    </footer>
  );
}
