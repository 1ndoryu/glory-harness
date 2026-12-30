import { createSignal, Show } from "solid-js";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { PieComposer } from "./composer/PieComposer";
import { SelectorModelo } from "./SelectorModelo";
import { SugerenciasComposer } from "./composer/SugerenciasComposer";
import { useSugerencias } from "./composer/useSugerencias";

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
      <AreaTexto
        valor={texto()}
        onCambio={setTexto}
        onSubmit={enviar}
        onTecla={(evento) => sug.alTecla(evento)}
        placeholder="Pide algo… (/ comandos, @ archivos, Enter envía)"
        filas={3}
        etiqueta="Mensaje para el agente"
        dataRol="composer"
      />
      <PieComposer puedeEnviar={texto().trim().length > 0 && !estado.turnoActivo} onEnviar={enviar} />
    </footer>
  );
}
