import { createEffect, For, Show } from "solid-js";
import { acciones, estado } from "../estado/tienda";
import { Composer } from "./Composer";
import { TarjetaAprobacion } from "./TarjetaAprobacion";
import { TarjetaTool } from "./TarjetaTool";

export function Chat() {
  let fin: HTMLDivElement | undefined;
  createEffect(() => {
    const total =
      estado.mensajes.reduce((n, m) => n + m.texto.length + m.razonamiento.length, 0) + estado.tools.length;
    if (total > 0) fin?.scrollIntoView({ block: "end" });
  });
  return (
    <section class="chat" aria-label="Conversación">
      <Show when={estado.cargando}>
        <p class="chat-vacio">Cargando…</p>
      </Show>
      <Show when={!estado.cargando && estado.sesionActivaId === null}>
        <div class="chat-vacio">
          <p class="vacio-titulo">Sin sesión activa</p>
          <p class="texto-tenue">Elige un proyecto en la barra lateral y crea una sesión.</p>
        </div>
      </Show>
      <Show when={!estado.cargando && estado.sesionActivaId !== null}>
        <div class="chat-lista">
          <Show when={estado.mensajes.length === 0 && estado.tools.length === 0}>
            <div class="chat-vacio">
              <p class="vacio-titulo">Escribe un mensaje para empezar</p>
              <p class="texto-tenue">
                Enter envía · Shift+Enter salto de línea · Tab cambia el modo · Ctrl+K abre la paleta
              </p>
            </div>
          </Show>
          <For each={estado.mensajes}>
            {(mensaje) => (
              <article class="mensaje" data-rol={mensaje.rol}>
                <Show when={mensaje.razonamiento.length > 0}>
                  <details class="razonamiento">
                    <summary>Razonamiento</summary>
                    <pre class="bloque-codigo">{mensaje.razonamiento}</pre>
                  </details>
                </Show>
                <p class="mensaje-texto">
                  {mensaje.texto}
                  <Show when={mensaje.enCurso}>
                    <span class="cursor-turno">▍</span>
                  </Show>
                </p>
              </article>
            )}
          </For>
          <For each={estado.tools}>
            {(tool) => <TarjetaTool tool={tool} />}
          </For>
          <Show when={estado.aprobacion}>
            {(aprobacion) => (
              <TarjetaAprobacion
                aprobacion={aprobacion()}
                onResponder={(decision) => void acciones.responder(decision)}
              />
            )}
          </Show>
          <div ref={fin} class="chat-fin" />
        </div>
        <Composer />
      </Show>
    </section>
  );
}
