import { For, onCleanup, onMount } from "solid-js";
import type { AgrupacionSesiones, OrdenSesiones } from "../estado/ordenSesiones";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";

const ORDENES: Array<{ valor: OrdenSesiones; etiqueta: string; detalle: string }> = [
  { valor: "reciente", etiqueta: "Reciente", detalle: "Última actividad" },
  { valor: "creada", etiqueta: "Creada", detalle: "Más nueva primero" },
  { valor: "nombre", etiqueta: "Nombre", detalle: "A-Z" },
  { valor: "manual", etiqueta: "Manual", detalle: "Arrastra para ordenar" },
];

const AGRUPACIONES: Array<{ valor: AgrupacionSesiones; etiqueta: string; detalle: string }> = [
  { valor: "ninguna", etiqueta: "Ninguna", detalle: "Lista plana" },
  { valor: "estado", etiqueta: "Estado", detalle: "Por actividad" },
];

/** Menú de orden y agrupación de sesiones (opencode: List options → Sort by / Group by). */
export function SelectorOrden() {
  let caja: HTMLDivElement | undefined;
  onMount(() => {
    const fuera = (evento: PointerEvent): void => {
      const objetivo = evento.target;
      if (!(objetivo instanceof Element)) return;
      if (caja !== undefined && caja.contains(objetivo)) return;
      if (objetivo.closest(".boton-orden") !== null) return;
      acciones.cerrarMenuOrden();
    };
    document.addEventListener("pointerdown", fuera);
    onCleanup(() => document.removeEventListener("pointerdown", fuera));
  });
  return (
    <div class="menu-orden" role="group" aria-label="Ordenar sesiones" ref={(el) => { caja = el; }}>
      <span class="selector-titulo">ordenar por</span>
      <div class="selector-opciones menu-orden-opciones">
        <For each={ORDENES}>
          {(item) => (
            <Boton
              variante="fila"
              activo={estado.preferenciasOrden.orden === item.valor}
              titulo={`Ordenar por ${item.etiqueta}`}
              onClick={() => acciones.cambiarOrdenSesiones(item.valor)}
            >
              <span class="fila-nombre">{item.etiqueta}</span>
              <span class="fila-detalle">{item.detalle}</span>
            </Boton>
          )}
        </For>
      </div>
      <span class="selector-titulo">agrupar</span>
      <div class="selector-opciones menu-orden-opciones">
        <For each={AGRUPACIONES}>
          {(item) => (
            <Boton
              variante="fila"
              activo={estado.preferenciasOrden.agrupacion === item.valor}
              titulo={`Agrupar por ${item.etiqueta}`}
              onClick={() => acciones.cambiarAgrupacionSesiones(item.valor)}
            >
              <span class="fila-nombre">{item.etiqueta}</span>
              <span class="fila-detalle">{item.detalle}</span>
            </Boton>
          )}
        </For>
      </div>
    </div>
  );
}
