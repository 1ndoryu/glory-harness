import { Show } from "solid-js";
import type { ModoAgente } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { siguienteTema, type TemaApp } from "../estado/tema";
import { Icono } from "../iconos/Icono";
import { Boton } from "./Boton";

const ICONO_TEMA: Record<TemaApp, string> = {
  opencode: "Code",
  claro: "Sun",
  oscuro: "Moon",
  analogico: "SlidersHorizontal",
};

const ETIQUETA_TEMA: Record<TemaApp, string> = {
  opencode: "opencode",
  claro: "claro",
  oscuro: "oscuro",
  analogico: "analógico",
};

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
  const provider = estado.seleccion?.provider ?? estado.meta.provider;
  const modelo = estado.seleccion?.modelo ?? estado.meta.modelo;
  const nivel = estado.seleccion?.razonamiento ?? null;
  const partes = [provider, modelo].filter((x) => x !== null);
  const base = partes.length === 0 ? "modelo auto" : partes.join(" · ");
  return nivel === null ? base : base + " · rz " + nivel;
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
        <Boton
          variante="chip"
          activo={estado.contextoAbierto}
          titulo="Ocupación del contexto: ver desglose (/context)"
          onClick={() => void acciones.alternarContexto()}
        >
          {etiquetaOcupacion()}
        </Boton>
        <Boton variante="chip" activo={estado.panelAbierto} titulo="Abrir o cerrar el panel" onClick={() => acciones.alternarPanel()}>
          panel
        </Boton>
        <Boton
          variante="chip"
          activo={estado.ajustesAbierto}
          titulo="Ajustes: proveedores, [sentinela], permisos, hooks, MCP, memorias y tema (Ctrl+,)"
          onClick={() => void acciones.alternarAjustes()}
        >
          ajustes
        </Boton>
        <Boton
          variante="chip"
          titulo="Exportar la sesión activa a Markdown"
          onClick={() => acciones.exportarSesion()}
        >
          exportar
        </Boton>
        <Boton
          variante="chip"
          titulo={`Tema ${ETIQUETA_TEMA[estado.tema]}: clic para cambiar a ${ETIQUETA_TEMA[siguienteTema(estado.tema)]}`}
          onClick={() => acciones.ciclarTema()}
        >
          <Icono nombre={ICONO_TEMA[estado.tema]} tamano={16} />
          tema: {ETIQUETA_TEMA[estado.tema]}
        </Boton>
        <Boton variante="chip" titulo="Paleta de comandos (Ctrl+K)" onClick={() => acciones.abrirPaleta()}>
          Ctrl+K
        </Boton>
      </div>
    </header>
  );
}
