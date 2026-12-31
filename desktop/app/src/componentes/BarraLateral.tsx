import { For, Show } from "solid-js";
import { acciones, estado, NOMBRE_TRANSPORTE } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { IconoApp } from "./IconoApp";

function sesionesFiltradas() {
  const texto = estado.busqueda.trim().toLowerCase();
  if (texto.length === 0) return estado.sesiones;
  return estado.sesiones.filter((s) => s.titulo.toLowerCase().includes(texto));
}

function inicial(nombre: string): string {
  return nombre.trim().charAt(0).toUpperCase() || "?";
}

/** Rail de 64 px: avatar por proyecto, «Nueva sesión» y acciones al pie. */
function RailLateral() {
  return (
    <div class="rail-lateral">
      <div class="rail-grupo">
        <For each={estado.proyectos}>
          {(proyecto) => (
            <Boton
              variante="icono"
              activo={proyecto.id === estado.proyectoActivoId}
              titulo={proyecto.nombre}
              onClick={() => void acciones.seleccionarProyecto(proyecto.id)}
            >
              <span class="rail-avatar">{inicial(proyecto.nombre)}</span>
            </Boton>
          )}
        </For>
        <Boton variante="icono" titulo="Nueva sesión" onClick={() => void acciones.nuevaSesion()}>
          <IconoApp trazo="mas" mac="Plus" tamano={16} />
        </Boton>
      </div>
      <div class="rail-pie">
        <Boton variante="icono" titulo="Cambiar tema" onClick={() => acciones.ciclarTema()}>
          <IconoApp trazo="ajustes" mac="Settings" tamano={16} />
        </Boton>
        <Boton variante="icono" titulo="Paleta de comandos (Ctrl+K)" onClick={() => acciones.abrirPaleta()}>
          <IconoApp trazo="ayuda" mac="Info" tamano={16} />
        </Boton>
      </div>
    </div>
  );
}

/** Panel: marca, filtro, «Nueva sesión» y listas de proyectos y sesiones. */
function PanelLateral() {
  return (
    <div class="panel-lateral">
      <div class="panel-cabecera">
        <span class="marca-nombre">glory-harness</span>
        <span class="marca-etiqueta">{NOMBRE_TRANSPORTE}</span>
      </div>
      <div class="panel-busqueda">
        <IconoApp trazo="buscar" mac="Search" tamano={16} clase="panel-busqueda-icono" />
        <AreaTexto
          valor={estado.busqueda}
          onCambio={(valor) => acciones.fijarBusqueda(valor)}
          placeholder="Filtrar sesiones"
          filas={1}
          etiqueta="Filtrar sesiones"
          clase="area-texto area-texto-busqueda"
        />
      </div>
      <Boton variante="secundario" titulo="Nueva sesión" onClick={() => void acciones.nuevaSesion()}>
        <IconoApp trazo="mas" mac="Plus" tamano={16} />
        Nueva sesión
      </Boton>
      <section class="bloque-lateral">
        <h2 class="titulo-bloque">Proyectos</h2>
        <div class="lista-lateral">
          <For each={estado.proyectos}>
            {(proyecto) => (
              <Boton
                variante="fila"
                activo={proyecto.id === estado.proyectoActivoId}
                onClick={() => void acciones.seleccionarProyecto(proyecto.id)}
              >
                <span class="fila-nombre">{proyecto.nombre}</span>
                <Show when={proyecto.rama.length > 0}>
                  <span class="fila-detalle">{proyecto.rama}</span>
                </Show>
              </Boton>
            )}
          </For>
        </div>
      </section>
      <section class="bloque-lateral bloque-sesiones">
        <h2 class="titulo-bloque">Sesiones</h2>
        <div class="lista-lateral">
          <For each={sesionesFiltradas()}>
            {(sesion) => (
              <Boton
                variante="fila"
                activo={sesion.id === estado.sesionActivaId}
                onClick={() => void acciones.seleccionarSesion(sesion.id)}
              >
                <span class="fila-nombre">{sesion.titulo}</span>
                <span class="fila-detalle">{sesion.actualizada}</span>
              </Boton>
            )}
          </For>
          <Show when={sesionesFiltradas().length === 0}>
            <p class="texto-tenue">Sin sesiones que coincidan.</p>
          </Show>
        </div>
      </section>
      <div class="pie-lateral">
        <span class="texto-tenue">transporte: {NOMBRE_TRANSPORTE}</span>
      </div>
    </div>
  );
}

/** Barra lateral con anatomía de opencode (24CA-2 F3b-2): rail + panel. */
export function BarraLateral() {
  return (
    <aside class="barra-lateral" aria-label="Proyectos y sesiones">
      <RailLateral />
      <PanelLateral />
    </aside>
  );
}
