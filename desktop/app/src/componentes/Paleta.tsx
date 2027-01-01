import { createMemo, createSignal, For } from "solid-js";
import type { ModoAgente, NivelRazonamiento, ZonaPanel } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";

interface ComandoPaleta {
  id: string;
  etiqueta: string;
  detalle: string;
  ejecutar: () => void;
}

function comandosContexto(): ComandoPaleta[] {
  return [
    {
      id: "compactar",
      etiqueta: "Compactar contexto",
      detalle: "resume el historial para liberar ventana",
      ejecutar: () => void acciones.compactar(),
    },
    {
      id: "selector-modelo",
      etiqueta: "Elegir modelo y razonamiento",
      detalle: "abre el selector del composer",
      ejecutar: () => acciones.abrirSelectorModelo(),
    },
  ];
}

function comandosRazonamiento(): ComandoPaleta[] {
  const niveles: Array<{ nivel: NivelRazonamiento | null; etiqueta: string }> = [
    { nivel: null, etiqueta: "Razonamiento automático" },
    { nivel: "none", etiqueta: "Razonamiento none" },
    { nivel: "low", etiqueta: "Razonamiento low" },
    { nivel: "medium", etiqueta: "Razonamiento medium" },
    { nivel: "high", etiqueta: "Razonamiento high" },
  ];
  return niveles.map(({ nivel, etiqueta }) => ({
    id: "rz-" + (nivel ?? "auto"),
    etiqueta,
    detalle: "fija el nivel de razonamiento",
    ejecutar: () => void acciones.cambiarRazonamiento(nivel),
  }));
}

function comandosModelos(): ComandoPaleta[] {
  return estado.proveedores.flatMap((proveedor) =>
    proveedor.modelos.map((modelo) => ({
      id: "modelo-" + proveedor.id + "-" + modelo,
      etiqueta: "Modelo: " + proveedor.id + "/" + modelo,
      detalle: "cambia el modelo del turno",
      ejecutar: () => void acciones.cambiarModelo(proveedor.id, modelo),
    })),
  );
}

function comandosBase(): ComandoPaleta[] {
  const zonas: Array<{ id: ZonaPanel; etiqueta: string }> = [
    { id: "cambios", etiqueta: "Ver cambios" },
    { id: "archivos", etiqueta: "Ver archivos" },
    { id: "terminal", etiqueta: "Ver terminal" },
    { id: "tareas", etiqueta: "Ver tareas" },
    { id: "meta", etiqueta: "Ver meta" },
  ];
  const modos: Array<{ modo: ModoAgente; etiqueta: string }> = [
    { modo: "plan", etiqueta: "Modo plan" },
    { modo: "predeterminado", etiqueta: "Modo predeterminado" },
    { modo: "autonomo", etiqueta: "Modo autónomo" },
  ];
  const comandos: ComandoPaleta[] = [
    {
      id: "modo",
      etiqueta: "Cambiar modo",
      detalle: "cicla plan, predeterminado y autónomo",
      ejecutar: () => void acciones.ciclarModo(),
    },
    {
      id: "nueva",
      etiqueta: "Nueva sesión",
      detalle: "crea una sesión en el proyecto activo",
      ejecutar: () => void acciones.nuevaSesion(),
    },
    {
      id: "panel",
      etiqueta: "Abrir o cerrar panel",
      detalle: "cambios, archivos, terminal y meta",
      ejecutar: () => acciones.alternarPanel(),
    },
    {
      id: "dividir",
      etiqueta: "Dividir panel",
      detalle: "abre o cierra el segundo panel en paralelo",
      ejecutar: () => acciones.alternarPanelSecundario(),
    },
    {
      id: "ajustes",
      etiqueta: "Abrir ajustes",
      detalle: "proveedores, sentinela, permisos, hooks, MCP, memorias y tema",
      ejecutar: () => void acciones.alternarAjustes(),
    },
  ];
  for (const { modo, etiqueta } of modos) {
    comandos.push({
      id: `modo-${modo}`,
      etiqueta,
      detalle: "fija el modo del turno",
      ejecutar: () => void acciones.cambiarModo(modo),
    });
  }
  for (const zona of zonas) {
    comandos.push({
      id: `zona-${zona.id}`,
      etiqueta: zona.etiqueta,
      detalle: "abre el panel en esa zona",
      ejecutar: () => acciones.abrirPanel(zona.id),
    });
  }
  return [...comandos, ...comandosContexto(), ...comandosRazonamiento(), ...comandosModelos()];
}

export function Paleta() {
  const [filtro, setFiltro] = createSignal("");
  const comandos = createMemo(() => {
    const texto = filtro().trim().toLowerCase();
    const todos = comandosBase();
    if (texto.length === 0) return todos;
    return todos.filter((c) => `${c.etiqueta} ${c.detalle}`.toLowerCase().includes(texto));
  });
  const ejecutar = (comando: ComandoPaleta | undefined) => {
    if (comando === undefined) return;
    acciones.cerrarPaleta();
    comando.ejecutar();
  };
  return (
    <div class="paleta-velo" onClick={() => acciones.cerrarPaleta()}>
      <div class="paleta-caja" onClick={(evento) => evento.stopPropagation()}>
        <AreaTexto
          valor={filtro()}
          onCambio={setFiltro}
          onSubmit={() => ejecutar(comandos()[0])}
          placeholder="Buscar comando…"
          filas={1}
          autoFoco
          etiqueta="Buscar comando"
          clase="area-texto area-texto-paleta"
        />
        <div class="paleta-lista">
          <For each={comandos()} fallback={<p class="texto-tenue">Sin comandos que coincidan.</p>}>
            {(comando) => (
              <Boton variante="fila" onClick={() => ejecutar(comando)}>
                <span class="fila-nombre">{comando.etiqueta}</span>
                <span class="fila-detalle">{comando.detalle}</span>
              </Boton>
            )}
          </For>
        </div>
        <p class="texto-tenue paleta-pie">Enter ejecuta el primero · Esc cierra</p>
      </div>
    </div>
  );
}
