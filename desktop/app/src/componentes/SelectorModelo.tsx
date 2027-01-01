import { For, Show } from "solid-js";
import type { NivelRazonamiento, ProveedorModelo } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";
import { PanelFlotante } from "./PanelFlotante";

const NIVELES: Array<{ nivel: NivelRazonamiento | null; etiqueta: string }> = [
  { nivel: null, etiqueta: "auto" },
  { nivel: "none", etiqueta: "none" },
  { nivel: "low", etiqueta: "low" },
  { nivel: "medium", etiqueta: "medium" },
  { nivel: "high", etiqueta: "high" },
];

function esModeloActivo(proveedor: ProveedorModelo, modelo: string): boolean {
  return estado.seleccion?.provider === proveedor.id && estado.seleccion?.modelo === modelo;
}

function razonamientoActivo(nivel: NivelRazonamiento | null): boolean {
  return (estado.seleccion?.razonamiento ?? null) === nivel;
}

function etiquetaClaves(claves: number): string {
  if (claves === 0) return "";
  return claves === 1 ? " · 1 clave" : ` · ${claves} claves`;
}

export function SelectorModelo() {
  return (
    <PanelFlotante clase="selector-modelo" etiqueta="Modelo y razonamiento">
      <span class="selector-titulo">modelo</span>
      <For
        each={estado.proveedores}
        fallback={<p class="selector-pie">Sin proveedores disponibles.</p>}
      >
        {(proveedor) => (
          <div class="selector-grupo">
            <span class="selector-proveedor">
              {proveedor.id}
              {etiquetaClaves(proveedor.claves)}
            </span>
            <Show
              when={proveedor.modelos.length > 0}
              fallback={<span class="selector-pie">sin catálogo de modelos</span>}
            >
              <div class="selector-opciones selector-modelos">
                <For each={proveedor.modelos}>
                  {(modelo) => (
                    <Boton
                      variante="fila"
                      activo={esModeloActivo(proveedor, modelo)}
                      titulo={`Usar ${proveedor.id}/${modelo}`}
                      onClick={() => void acciones.cambiarModelo(proveedor.id, modelo)}
                    >
                      <span class="fila-nombre">{modelo}</span>
                      <Show when={esModeloActivo(proveedor, modelo)}>
                        <span class="fila-detalle">actual</span>
                      </Show>
                    </Boton>
                  )}
                </For>
              </div>
            </Show>
          </div>
        )}
      </For>
      <span class="selector-titulo">razonamiento</span>
      <div class="selector-opciones selector-niveles">
        <For each={NIVELES}>
          {(item) => (
            <Boton
              variante="chip"
              activo={razonamientoActivo(item.nivel)}
              titulo={
                item.nivel === null
                  ? "Conservar el razonamiento actual"
                  : `Razonamiento ${item.nivel}`
              }
              onClick={() => void acciones.cambiarRazonamiento(item.nivel)}
            >
              {item.etiqueta}
            </Boton>
          )}
        </For>
      </div>
      <p class="selector-pie">El modelo se aplica al instante · Esc cierra</p>
    </PanelFlotante>
  );
}
