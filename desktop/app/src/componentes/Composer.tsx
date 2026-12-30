import { createSignal, Show } from "solid-js";
import type { ModoAgente } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";

const ETIQUETA_MODO: Record<ModoAgente, string> = {
  plan: "plan",
  predeterminado: "predeterminado",
  autonomo: "autónomo",
};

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
        <span class="texto-tenue">modo: {ETIQUETA_MODO[estado.modo]} · Tab cambia</span>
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
