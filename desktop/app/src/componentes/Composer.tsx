import { createSignal, Show } from "solid-js";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { PieComposer } from "./composer/PieComposer";
import { SelectorModelo } from "./SelectorModelo";
import { SugerenciasComposer } from "./composer/SugerenciasComposer";
import { useSugerencias } from "./composer/useSugerencias";
import { TarjetaAprobacion } from "./TarjetaAprobacion";

/**
 * Composer con anatomía de opencode (24CA-2 F3b-2): el dock de permiso flota
 * sobre la caja de prompt, y la caja reúne el área de texto y la barra del pie.
 */
export function Composer() {
  const [texto, setTexto] = createSignal("");
  const sug = useSugerencias(texto, setTexto);
  const enviar = () => {
    const valor = texto().trim();
    if (valor.length === 0 || estado.turnoActivo) return;
    setTexto("");
    void acciones.enviar(valor);
  };
  return (
    <footer class="composer">
      <Show when={estado.aprobacion}>
        {(aprobacion) => (
          <TarjetaAprobacion
            aprobacion={aprobacion()}
            onResponder={(decision) => void acciones.responder(decision)}
          />
        )}
      </Show>
      <Show when={estado.selectorModeloAbierto}>
        <SelectorModelo />
      </Show>
      <Show when={sug.abiertas()}>
        <SugerenciasComposer
          titulo={sug.titulo()}
          opciones={sug.opciones()}
          activo={sug.activo()}
          onElegir={(i) => sug.elegir(i)}
        />
      </Show>
      <div class="composer-caja">
        <AreaTexto
          valor={texto()}
          onCambio={setTexto}
          onSubmit={enviar}
          onTecla={(evento) => sug.alTecla(evento)}
          placeholder="Pide algo… (/ comandos, @ archivos, Enter envía)"
          filas={3}
          etiqueta="Mensaje para el agente"
          clase="area-texto area-texto-prompt"
          dataRol="composer"
        />
        <PieComposer puedeEnviar={texto().trim().length > 0 && !estado.turnoActivo} onEnviar={enviar} />
      </div>
    </footer>
  );
}
