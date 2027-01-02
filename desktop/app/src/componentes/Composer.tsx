import { createEffect, createSignal, Show } from "solid-js";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { PieComposer } from "./composer/PieComposer";
import { ColaMensajes } from "./composer/ColaMensajes";
import { PanelContexto } from "./PanelContexto";
import { SelectorModelo } from "./SelectorModelo";
import { SugerenciasComposer } from "./composer/SugerenciasComposer";
import { alTeclaHistorial } from "./composer/useHistorial";
import { useSugerencias } from "./composer/useSugerencias";
import { TarjetaAprobacion } from "./TarjetaAprobacion";
import { TarjetaPlan } from "./TarjetaPlan";

/**
 * Composer con anatomía de opencode (24CA-2 F3b-2): el dock de permiso flota
 * sobre la caja de prompt, y la caja reúne el área de texto y la barra del pie.
 */
export function Composer() {
  const [texto, setTexto] = createSignal("");
  const sug = useSugerencias(texto, setTexto);
  /* [V107] Primero la lista de sugerencias; si está cerrada, ↑/↓ recorren el historial. */
  const alTecla = (evento: KeyboardEvent) => {
    if (sug.alTecla(evento)) return;
    alTeclaHistorial(evento, setTexto);
  };
  /* [V98] "Editar" tras rebobinar deja el mensaje en el composer. */
  createEffect(() => {
    const borrador = estado.borradorComposer;
    if (borrador !== null) {
      setTexto(borrador);
      acciones.limpiarBorrador();
    }
  });
  const enviar = () => {
    const valor = texto().trim();
    if (valor.length === 0) return;
    setTexto("");
    void acciones.enviar(valor);
  };
  /* [V99] Editar un mensaje en cola: vuelve al composer y sale de la cola. */
  const editarDeCola = (indice: number) => {
    const item = estado.cola[indice];
    if (item === undefined) return;
    acciones.quitarDeCola(indice);
    setTexto(item);
  };
  return (
    <footer class="composer">
      <Show when={estado.plan}>
        {(plan) => (
          <TarjetaPlan
            plan={plan()}
            onAccion={(accion) => void acciones.accionPlan(accion)}
            onEditar={(ruta, contenido) => void acciones.editarCambioPlan(ruta, contenido)}
          />
        )}
      </Show>
      <Show when={estado.archivosTramo.length > 0}>
        <div class="tramo-aviso">
          <span class="tramo-texto">
            {estado.archivosTramo.length} archivo(s) tocados por el tramo rebobinado
          </span>
          <Boton
            variante="secundario"
            titulo="Restaurar los archivos a como estaban antes del tramo"
            onClick={() => void acciones.restaurarArchivos()}
          >
            Restaurar archivos
          </Boton>
          <Boton variante="fantasma" titulo="No restaurar" onClick={() => acciones.ignorarArchivosTramo()}>
            Ignorar
          </Boton>
        </div>
      </Show>
      <Show when={estado.aprobacion}>
        {(aprobacion) => (
          <TarjetaAprobacion
            aprobacion={aprobacion()}
            onResponder={(decision, nota) => void acciones.responder(decision, nota)}
          />
        )}
      </Show>
      <Show when={estado.selectorModeloAbierto}>
        <SelectorModelo />
      </Show>
      <Show when={estado.contextoAbierto}>
        <PanelContexto />
      </Show>
      <Show when={estado.cola.length > 0}>
        <ColaMensajes
          items={estado.cola}
          turnoActivo={estado.turnoActivo}
          onQuitar={(i) => acciones.quitarDeCola(i)}
          onEditar={editarDeCola}
          onAhora={(i) => void acciones.detenerYEnviar(i)}
        />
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
          onTecla={alTecla}
          placeholder="Pide algo… (/ comandos, @ archivos, Enter envía)"
          filas={3}
          etiqueta="Mensaje para el agente"
          clase="area-texto area-texto-prompt"
          dataRol="composer"
        />
        <PieComposer puedeEnviar={texto().trim().length > 0} onEnviar={enviar} />
      </div>
    </footer>
  );
}
