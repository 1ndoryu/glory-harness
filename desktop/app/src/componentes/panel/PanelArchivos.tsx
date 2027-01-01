import { createMemo, createSignal, For, onMount, Show } from "solid-js";
import type { EntradaBusqueda } from "../../api/tipos";
import { acciones, estado } from "../../estado/tienda";
import { AreaTexto } from "../AreaTexto";
import { Boton } from "../Boton";

function FilaArchivo(props: { entrada: EntradaBusqueda }) {
  const esDir = (): boolean => props.entrada.tipo === "directorio";
  const abierto = (): boolean => estado.arbol[props.entrada.ruta] !== undefined;
  const hijos = (): EntradaBusqueda[] => estado.arbol[props.entrada.ruta] ?? [];
  const activo = (): boolean => estado.archivoRuta === props.entrada.ruta;
  const abrir = (): void => {
    if (esDir()) void acciones.alternarCarpeta(props.entrada.ruta);
    else void acciones.abrirArchivo(props.entrada.ruta);
  };
  return (
    <>
      <Boton
        variante="fila"
        activo={activo()}
        clase="arbol-fila"
        titulo={props.entrada.ruta}
        onClick={abrir}
      >
        <span class="arbol-marca" data-dir={esDir() ? "si" : "no"}>
          {esDir() ? (abierto() ? "▾" : "▸") : "·"}
        </span>
        <span class="arbol-nombre">{props.entrada.nombre}</span>
      </Boton>
      <Show when={esDir() && abierto()}>
        <div class="arbol-hijos">
          <For each={hijos()}>{(hijo) => <FilaArchivo entrada={hijo} />}</For>
        </div>
      </Show>
    </>
  );
}

function VisorArchivo() {
  const lineas = createMemo(() =>
    (estado.archivoVisto?.contenido ?? "").replace(/\r\n?/g, "\n").replace(/\n$/, "").split("\n"),
  );
  return (
    <div class="visor" data-ruta={estado.archivoVisto?.ruta ?? estado.archivoRuta ?? ""}>
      <div class="visor-cabeza">
        <span class="panel-titulo">{estado.archivoVisto?.ruta ?? estado.archivoRuta}</span>
        <span class="texto-tenue">{estado.archivoVisto?.lineas ?? 0} líneas</span>
        <Boton variante="chip" titulo="Cerrar el visor" onClick={() => acciones.cerrarArchivo()}>
          Cerrar
        </Boton>
      </div>
      <pre class="visor-codigo">
        <For each={lineas()}>
          {(linea, i) => (
            <span class="visor-linea">
              <span class="visor-num">{i() + 1}</span>
              <span class="visor-texto">
                {linea}
                {"\n"}
              </span>
            </span>
          )}
        </For>
      </pre>
    </div>
  );
}

function BuscadorArchivos() {
  const [consulta, setConsulta] = createSignal("");
  const [resultados, setResultados] = createSignal<EntradaBusqueda[]>([]);
  const [buscado, setBuscado] = createSignal(false);
  const buscar = async (): Promise<void> => {
    const texto = consulta().trim();
    if (texto.length === 0) {
      setResultados([]);
      setBuscado(false);
      return;
    }
    try {
      const encontrados = await acciones.buscarArchivos(texto);
      setResultados(encontrados);
    } catch {
      setResultados([]);
    }
    setBuscado(true);
  };
  return (
    <>
      <div class="archivos-busqueda">
        <AreaTexto
          valor={consulta()}
          onCambio={setConsulta}
          onSubmit={() => void buscar()}
          placeholder="Buscar archivos por nombre (Enter)"
          filas={1}
          etiqueta="Buscar archivos en el workspace"
          clase="area-texto area-texto-busqueda"
          dataRol="archivos-buscar"
        />
      </div>
      <Show when={buscado()}>
        <For
          each={resultados()}
          fallback={<p class="texto-tenue">Sin coincidencias.</p>}
        >
          {(entrada) => (
            <Boton
              variante="fila"
              titulo={entrada.ruta}
              onClick={() => void acciones.abrirArchivo(entrada.ruta)}
            >
              <span class="arbol-nombre">{entrada.ruta}</span>
            </Boton>
          )}
        </For>
      </Show>
    </>
  );
}

/** [V100] Panel `Archivos`: árbol perezoso, búsqueda y visor con líneas. */
export function PanelArchivos() {
  onMount(() => {
    void acciones.cargarArbol("");
  });
  return (
    <div class="panel-datos" data-zona="archivos">
      <BuscadorArchivos />
      <Show when={estado.archivoVisto !== null || estado.archivoRuta !== null}>
        <VisorArchivo />
      </Show>
      <div class="arbol">
        <For each={estado.arbolRaiz} fallback={<p class="texto-tenue">Sin archivos en el workspace.</p>}>
          {(entrada) => <FilaArchivo entrada={entrada} />}
        </For>
      </div>
    </div>
  );
}
