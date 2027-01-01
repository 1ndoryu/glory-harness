import { createMemo, createSignal, For, onMount, Show } from "solid-js";
import type { EntradaGitVista } from "../../api/tipos";
import { diffsPorArchivo, resumenDiff } from "../../estado/diff";
import {
  claseEstadoGit,
  esPreparado,
  esSinSeguir,
  etiquetaEstadoGit,
  resumenEstadoGit,
  tieneSinPreparar,
} from "../../estado/gitEstado";
import { acciones, estado } from "../../estado/tienda";
import { Boton } from "../Boton";
import { DiffBloque } from "../DiffBloque";

function AccionesCambio(props: { entrada: EntradaGitVista }) {
  const [confirmar, setConfirmar] = createSignal(false);
  const ruta = (): string => props.entrada.ruta;
  const estadoGit = (): string => props.entrada.estado;
  const confirmarRevertir = (): void => {
    setConfirmar(false);
    void acciones.accionGit("revertir", [ruta()]);
  };
  return (
    <div class="cambio-acciones">
      <Show when={!esSinSeguir(estadoGit()) && tieneSinPreparar(estadoGit())}>
        <Boton
          variante="chip"
          titulo="Preparar el archivo (git add)"
          onClick={() => void acciones.accionGit("preparar", [ruta()])}
        >
          Preparar
        </Boton>
      </Show>
      <Show when={esPreparado(estadoGit())}>
        <Boton
          variante="chip"
          titulo="Quitar del índice (git restore --staged)"
          onClick={() => void acciones.accionGit("quitar", [ruta()])}
        >
          Quitar
        </Boton>
      </Show>
      <Show when={!esSinSeguir(estadoGit())}>
        <Show
          when={confirmar()}
          fallback={
            <Boton variante="chip" titulo="Descartar los cambios del archivo" onClick={() => setConfirmar(true)}>
              Revertir
            </Boton>
          }
        >
          <Boton variante="peligro" titulo="Confirmar revertir el archivo" onClick={confirmarRevertir}>
            Confirmar revertir
          </Boton>
          <Boton variante="chip" titulo="Cancelar revertir" onClick={() => setConfirmar(false)}>
            Cancelar
          </Boton>
        </Show>
      </Show>
    </div>
  );
}

function FilaCambio(props: {
  entrada: EntradaGitVista;
  secciones: () => { staged: Record<string, string>; unstaged: Record<string, string> };
}) {
  const diff = (): string => {
    const { staged, unstaged } = props.secciones();
    return [staged[props.entrada.ruta] ?? "", unstaged[props.entrada.ruta] ?? ""]
      .filter((d) => d.length > 0)
      .join("");
  };
  return (
    <div class="cambio" data-clase={claseEstadoGit(props.entrada.estado)} data-estado={etiquetaEstadoGit(props.entrada.estado)} data-ruta={props.entrada.ruta}>
      <div class="cambio-cabeza">
        <span class="cambio-ruta">{props.entrada.ruta}</span>
        <span class="cambio-etiqueta">{etiquetaEstadoGit(props.entrada.estado)}</span>
        <span class="cambio-resumen">{resumenEstadoGit(props.entrada.estado)}</span>
      </div>
      <AccionesCambio entrada={props.entrada} />
      <Show when={diff().length > 0}>
        <details class="cambio-diff" open>
          <summary>
            <span>diff</span>
            <span class="cambio-diff-resumen">{resumenDiff(diff())}</span>
          </summary>
          <DiffBloque diff={diff()} />
        </details>
      </Show>
    </div>
  );
}

function SelectorRepo() {
  return (
    <div class="panel-fila">
      <span class="panel-etiqueta">repos</span>
      <div class="panel-chips">
        <For each={estado.gitRepos}>
          {(repo) => (
            <Boton
              variante="chip"
              activo={estado.gitRepoRuta === repo.ruta}
              titulo={`Ver los cambios de ${repo.nombre}`}
              onClick={() => void acciones.seleccionarRepoGit(repo.ruta)}
            >
              {repo.nombre}
            </Boton>
          )}
        </For>
      </div>
    </div>
  );
}

function EstadoRepo() {
  const secciones = createMemo(() => ({
    staged: diffsPorArchivo(estado.gitEstado?.diff_staged ?? ""),
    unstaged: diffsPorArchivo(estado.gitEstado?.diff_unstaged ?? ""),
  }));
  return (
    <Show when={estado.gitEstado} fallback={<p class="texto-tenue">Cargando estado Git…</p>}>
      {(git) => (
        <>
          <div class="git-resumen">
            <span class="git-rama">{git().rama ?? "sin rama"}</span>
            <span class="texto-tenue">
              {git().entradas.length} cambio(s){git().truncado ? " · truncado" : ""}
            </span>
            <Boton variante="chip" titulo="Refrescar estado Git" onClick={() => void acciones.refrescarGitEstado()}>
              Refrescar
            </Boton>
          </div>
          <Show
            when={git().aplicable}
            fallback={<p class="texto-tenue">{git().mensaje ?? "El workspace no es un repositorio Git."}</p>}
          >
            <For
              each={git().entradas}
              fallback={<p class="texto-tenue">Sin cambios en este repositorio.</p>}
            >
              {(entrada) => <FilaCambio entrada={entrada} secciones={secciones} />}
            </For>
          </Show>
        </>
      )}
    </Show>
  );
}

/** [V100] Panel `Cambios`: multi-repo, diff por archivo, preparar/quitar/revertir. */
export function PanelCambios() {
  onMount(() => {
    void acciones.cargarGit();
  });
  return (
    <div class="panel-datos" data-zona="cambios">
      <Show
        when={estado.gitRepos.length > 0}
        fallback={
          <p class="texto-tenue">
            {estado.gitCargando ? "Buscando repositorios Git…" : "Sin repositorios Git en el workspace."}
          </p>
        }
      >
        <Show when={estado.gitRepos.length > 1}>
          <SelectorRepo />
        </Show>
        <EstadoRepo />
      </Show>
    </div>
  );
}
