import { onCleanup, onMount, Show } from "solid-js";
import type { DecisionAprobacion } from "./api/tipos";
import { Aviso } from "./componentes/Aviso";
import { BarraLateral } from "./componentes/BarraLateral";
import { BarraMovil } from "./componentes/BarraMovil";
import { Cabecera } from "./componentes/Cabecera";
import { Chat } from "./componentes/Chat";
import { Paleta } from "./componentes/Paleta";
import { PanelAjustes } from "./componentes/PanelAjustes";
import { PanelLateral } from "./componentes/PanelLateral";
import { acciones, estado } from "./estado/tienda";

function esCampoTexto(objetivo: EventTarget | null): boolean {
  return objetivo instanceof HTMLTextAreaElement || objetivo instanceof HTMLInputElement;
}

function teclasDeAprobacion(tecla: string): DecisionAprobacion | null {
  if (tecla === "y") return "permitir";
  if (tecla === "s") return "permitir_sesion";
  if (tecla === "a") return "permitir_siempre";
  if (tecla === "n") return "rechazar";
  return null;
}

function atajoPaleta(evento: KeyboardEvent): boolean {
  const conCtrl = evento.ctrlKey || evento.metaKey;
  if (!conCtrl || (evento.key !== "k" && evento.key !== "p")) return false;
  evento.preventDefault();
  if (estado.paletaAbierta) acciones.cerrarPaleta();
  else acciones.abrirPaleta();
  return true;
}

function atajoAjustes(evento: KeyboardEvent): boolean {
  const conCtrl = evento.ctrlKey || evento.metaKey;
  if (!conCtrl || evento.key !== ",") return false;
  evento.preventDefault();
  if (estado.ajustesAbierto) acciones.cerrarAjustes();
  else void acciones.alternarAjustes();
  return true;
}

function atajoEscape(evento: KeyboardEvent): boolean {
  if (evento.defaultPrevented || evento.key !== "Escape") return false;
  if (estado.paletaAbierta) acciones.cerrarPaleta();
  else if (estado.ajustesAbierto) acciones.cerrarAjustes();
  else if (estado.selectorModeloAbierto) acciones.cerrarSelectorModelo();
  else if (estado.menuOrdenAbierto) acciones.cerrarMenuOrden();
  else if (estado.turnoActivo) void acciones.cancelar();
  else if (estado.panelAbierto) acciones.cerrarPanel();
  return true;
}

function atajoModo(evento: KeyboardEvent): boolean {
  if (evento.defaultPrevented) return false;
  if (evento.key !== "Tab" || evento.shiftKey || evento.ctrlKey || evento.metaKey || evento.altKey) return false;
  if (estado.paletaAbierta || estado.selectorModeloAbierto || estado.ajustesAbierto) return false;
  const enArea = esCampoTexto(evento.target);
  const enFondo = evento.target === document.body || evento.target === document.documentElement;
  if (!enArea && !enFondo) return false;
  evento.preventDefault();
  void acciones.ciclarModo();
  return true;
}

function atajoAprobacion(evento: KeyboardEvent): boolean {
  if (estado.aprobacion === null || esCampoTexto(evento.target) || evento.ctrlKey || evento.metaKey || evento.altKey) {
    return false;
  }
  const decision = teclasDeAprobacion(evento.key);
  if (decision === null) return false;
  evento.preventDefault();
  void acciones.responder(decision);
  return true;
}

function manejarTecla(evento: KeyboardEvent): void {
  if (atajoPaleta(evento)) return;
  if (atajoAjustes(evento)) return;
  if (atajoEscape(evento)) return;
  if (atajoModo(evento)) return;
  atajoAprobacion(evento);
}

function estadoPaneles(): "cerrado" | "abierto" | "doble" {
  if (!estado.panelAbierto) return "cerrado";
  return estado.panelSecundarioAbierto ? "doble" : "abierto";
}

export function App() {
  onMount(() => {
    window.addEventListener("keydown", manejarTecla);
    void acciones.iniciar();
  });
  onCleanup(() => {
    window.removeEventListener("keydown", manejarTecla);
    acciones.detener();
  });
  return (
    <div class="app" data-panel={estadoPaneles()} data-movil={estado.zonaMovil}>
      <BarraLateral />
      <main class="zona-central">
        <Cabecera />
        <Show when={estado.aviso}>
          {(aviso) => <Aviso aviso={aviso()} onCerrar={() => acciones.cerrarAviso()} />}
        </Show>
        <Chat />
      </main>
      <Show when={estado.panelAbierto}>
        <PanelLateral slot="principal" />
      </Show>
      <Show when={estado.panelAbierto && estado.panelSecundarioAbierto}>
        <PanelLateral slot="secundario" />
      </Show>
      <Show when={estado.paletaAbierta}>
        <Paleta />
      </Show>
      <Show when={estado.ajustesAbierto}>
        <PanelAjustes />
      </Show>
      <BarraMovil />
    </div>
  );
}
