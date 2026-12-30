import { For, Show } from "solid-js";
import { acciones, estado, NOMBRE_TRANSPORTE } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";

function sesionesFiltradas() {
  const texto = estado.busqueda.trim().toLowerCase();
  if (texto.length === 0) return estado.sesiones;
  return estado.sesiones.filter((s) => s.titulo.toLowerCase().includes(texto));
}

export function BarraLateral() {
  return (
    <aside class="barra-lateral" aria-label="Proyectos y sesiones">
      <div class="marca">
        <span class="marca-nombre">glory-harness</span>
        <span class="marca-etiqueta">{NOMBRE_TRANSPORTE}</span>
      </div>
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
        <AreaTexto
          valor={estado.busqueda}
          onCambio={(valor) => acciones.fijarBusqueda(valor)}
          placeholder="Filtrar sesiones"
          filas={1}
          etiqueta="Filtrar sesiones"
          clase="area-texto area-texto-busqueda"
        />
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
        <Boton variante="secundario" onClick={() => void acciones.nuevaSesion()}>
          + Nueva sesión
        </Boton>
      </section>
      <div class="pie-lateral">
        <span class="texto-tenue">transporte: {NOMBRE_TRANSPORTE}</span>
      </div>
    </aside>
  );
}
