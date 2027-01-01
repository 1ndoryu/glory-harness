import { createMemo, createSignal, For, onMount, Show } from "solid-js";
import type { ConsolaVista } from "../../api/tipos";
import { acciones, estado } from "../../estado/tienda";
import { AreaTexto } from "../AreaTexto";
import { Boton } from "../Boton";

function etiquetaConsola(consola: ConsolaVista, indice: number): string {
  const nombre = consola.comando.length > 18 ? consola.comando.slice(0, 18) + "…" : consola.comando;
  return nombre.length > 0 ? nombre : `consola ${indice + 1}`;
}

function estadoConsola(consola: ConsolaVista): string {
  return consola.viva ? "viva" : `fin · código ${consola.codigo === null ? "señal" : consola.codigo}`;
}

function SalidaConsola(props: { consola: ConsolaVista }) {
  return (
    <pre class="bloque-codigo consola-salida" data-consola={props.consola.id}>
      <For each={props.consola.lineas} fallback={"Sin salida todavía."}>
        {(linea) => (
          <span class={`consola-linea consola-${linea.flujo}`}>
            {linea.linea}
            {"\n"}
          </span>
        )}
      </For>
    </pre>
  );
}

function EntradaConsola() {
  const [texto, setTexto] = createSignal("");
  const enviar = (): void => {
    const valor = texto();
    if (valor.trim().length === 0) return;
    setTexto("");
    void acciones.escribirConsola(valor);
  };
  return (
    <AreaTexto
      valor={texto()}
      onCambio={setTexto}
      onSubmit={enviar}
      placeholder="Escribe un comando y pulsa Enter"
      filas={1}
      etiqueta="Entrada de la consola"
      clase="area-texto area-texto-consola"
      dataRol="consola-entrada"
    />
  );
}

function ConsolaActiva() {
  const activa = createMemo(
    () => estado.consolas.find((c) => c.id === estado.consolaActivaId) ?? null,
  );
  return (
    <Show
      when={activa()}
      fallback={<p class="texto-tenue">Sin consolas. Abre una con «+ Nueva».</p>}
    >
      {(consola) => (
        <>
          <div class="terminal-cabeza">
            <span class="panel-titulo">$ {consola().comando}</span>
            <span class="texto-tenue">{estadoConsola(consola())}</span>
            <Show when={consola().viva}>
              <Boton variante="chip" titulo="Matar la consola activa" onClick={() => void acciones.matarConsola()}>
                Matar
              </Boton>
            </Show>
          </div>
          <SalidaConsola consola={consola()} />
          <Show
            when={consola().viva}
            fallback={<p class="texto-tenue">La consola terminó: no admite más entrada.</p>}
          >
            <EntradaConsola />
          </Show>
        </>
      )}
    </Show>
  );
}

/** [V100] Panel `Terminal`: consolas PTY de la sesión con pestañas y stdin. */
export function PanelTerminal() {
  onMount(() => {
    void acciones.cargarConsolas();
  });
  return (
    <div class="panel-datos" data-zona="terminal">
      <div class="terminal-tabs">
        <For each={estado.consolas}>
          {(consola, i) => (
            <Boton
              variante="chip"
              activo={consola.id === estado.consolaActivaId}
              titulo={consola.comando}
              onClick={() => void acciones.seleccionarConsola(consola.id)}
            >
              {etiquetaConsola(consola, i())}
            </Boton>
          )}
        </For>
        <Boton variante="chip" titulo="Abrir una consola nueva" onClick={() => void acciones.crearConsola()}>
          + Nueva
        </Boton>
        <Boton variante="chip" titulo="Refrescar las consolas" onClick={() => void acciones.cargarConsolas()}>
          Refrescar
        </Boton>
      </div>
      <ConsolaActiva />
    </div>
  );
}
