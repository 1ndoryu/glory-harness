import { Show } from "solid-js";
import type { ModoAgente } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";

const ETIQUETA_MODO: Record<ModoAgente, string> = {
  plan: "plan",
  predeterminado: "predeterminado",
  autonomo: "autónomo",
};

function tituloSesion(): string {
  const sesion = estado.sesiones.find((s) => s.id === estado.sesionActivaId);
  if (sesion !== undefined) return sesion.titulo;
  const proyecto = estado.proyectos.find((p) => p.id === estado.proyectoActivoId);
  return proyecto !== undefined ? proyecto.nombre : "glory-harness";
}

function ramaProyecto(): string | null {
  const proyecto = estado.proyectos.find((p) => p.id === estado.proyectoActivoId);
  return proyecto !== undefined ? proyecto.rama : null;
}

function etiquetaOcupacion(): string {
  return estado.ocupacion === null ? "ctx —" : `ctx ${Math.round(estado.ocupacion)}%`;
}

function etiquetaModelo(): string {
  const partes = [estado.meta.provider, estado.meta.modelo].filter((x) => x !== null);
  return partes.length === 0 ? "sin modelo" : partes.join(" · ");
}

export function Cabecera() {
  return (
    <header class="cabecera">
      <div class="cabecera-titulo">
        <h1 class="cabecera-nombre">{tituloSesion()}</h1>
        <Show when={estado.turnoActivo}>
          <span class="punto-turno" />
        </Show>
      </div>
      <div class="cabecera-chips">
        <Boton variante="chip" titulo="Tab para cambiar el modo" onClick={() => void acciones.ciclarModo()}>
          modo: {ETIQUETA_MODO[estado.modo]}
        </Boton>
        <Show when={ramaProyecto()}>
          {(rama) => <span class="chip" title="Rama del proyecto">{rama()}</span>}
        </Show>
        <span class="chip" title="Modelo activo">{etiquetaModelo()}</span>
        <span class="chip" title="Ocupación del contexto">{etiquetaOcupacion()}</span>
        <Boton variante="chip" activo={estado.panelAbierto} titulo="Abrir o cerrar el panel" onClick={() => acciones.alternarPanel()}>
          panel
        </Boton>
        <Boton variante="chip" titulo="Paleta de comandos (Ctrl+K)" onClick={() => acciones.abrirPaleta()}>
          Ctrl+K
        </Boton>
      </div>
    </header>
  );
}
