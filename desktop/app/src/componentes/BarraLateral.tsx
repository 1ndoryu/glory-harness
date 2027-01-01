import { createSignal, For, Show } from "solid-js";
import type { Sesion } from "../api/tipos";
import { gruposDeSesiones, type GrupoSesiones } from "../estado/ordenSesiones";
import { acciones, estado, NOMBRE_TRANSPORTE } from "../estado/tienda";
import { AreaTexto } from "./AreaTexto";
import { Boton } from "./Boton";
import { IconoApp } from "./IconoApp";
import { SelectorOrden } from "./SelectorOrden";

function sesionesFiltradas(): Sesion[] {
  const texto = estado.busqueda.trim().toLowerCase();
  if (texto.length === 0) return estado.sesiones;
  return estado.sesiones.filter((s) => {
    if (s.titulo.toLowerCase().includes(texto)) return true;
    return (estado.etiquetas[s.id] ?? []).some((e) => e.toLowerCase().includes(texto));
  });
}

function gruposVisibles(): GrupoSesiones[] {
  return gruposDeSesiones(sesionesFiltradas(), estado.preferenciasOrden, estado.proyectoActivoId, {
    sesionActivaId: estado.sesionActivaId,
    turnoActivo: estado.turnoActivo,
  });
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

/** [V100] Editor inline de etiquetas de una sesión (Enter agrega, × quita). */
function EditorEtiquetas(props: { sesionId: string }) {
  const [texto, setTexto] = createSignal("");
  const etiquetas = (): string[] => estado.etiquetas[props.sesionId] ?? [];
  const agregar = (): void => {
    const valor = texto();
    setTexto("");
    acciones.agregarEtiqueta(props.sesionId, valor);
  };
  return (
    <div class="sesion-editor" data-rol="editor-etiqueta">
      <div class="sesion-etiquetas">
        <For each={etiquetas()} fallback={<span class="texto-tenue">Sin etiquetas</span>}>
          {(etiqueta) => (
            <span class="chip-etiqueta">
              {etiqueta}
              <Boton
                variante="icono"
                titulo={`Quitar la etiqueta ${etiqueta}`}
                onClick={() => acciones.quitarEtiqueta(props.sesionId, etiqueta)}
              >
                <IconoApp trazo="equis" mac="X" tamano={10} />
              </Boton>
            </span>
          )}
        </For>
      </div>
      <AreaTexto
        valor={texto()}
        onCambio={setTexto}
        onSubmit={agregar}
        placeholder="Etiqueta + Enter"
        filas={1}
        etiqueta="Nueva etiqueta de la sesión"
        clase="area-texto area-texto-etiqueta"
        dataRol="etiqueta-entrada"
      />
    </div>
  );
}

interface FilaSesionProps {
  sesion: Sesion;
  manual: boolean;
  arrastrando: string | null;
  onArrastre: (evento: PointerEvent, sesion: Sesion) => void;
}

/** Fila de sesión: clic abre; acciones al hover (fijar y arrastrar en Manual). */
function FilaSesion(props: FilaSesionProps) {
  const esActiva = (): boolean => props.sesion.id === estado.sesionActivaId;
  const esFijada = (): boolean => estado.preferenciasOrden.fijadas.includes(props.sesion.id);
  const etiquetas = (): string[] => estado.etiquetas[props.sesion.id] ?? [];
  const editorAbierto = (): boolean => estado.edicionEtiquetaId === props.sesion.id;
  const teclaAgarre = (evento: KeyboardEvent): void => {
    if (evento.key === "ArrowUp") {
      evento.preventDefault();
      acciones.moverSesionIndice(props.sesion.id, -1);
    } else if (evento.key === "ArrowDown") {
      evento.preventDefault();
      acciones.moverSesionIndice(props.sesion.id, 1);
    }
  };
  return (
    <div class="sesion-item">
      <div
        class="fila-sesion"
        data-sesion-id={props.sesion.id}
      data-activo={esActiva() ? "si" : "no"}
      data-fijada={esFijada() ? "si" : "no"}
      data-arrastrando={props.arrastrando === props.sesion.id ? "si" : "no"}
    >
      <Boton
        variante="fila"
        activo={esActiva()}
        onClick={() => void acciones.seleccionarSesion(props.sesion.id)}
      >
        <span class="fila-nombre">{props.sesion.titulo}</span>
        <span class="fila-detalle">{props.sesion.actualizada}</span>
      </Boton>
        <div class="acciones-fila">
          <Boton
            variante="icono"
            activo={esFijada()}
            titulo={esFijada() ? "Quitar de fijadas" : "Fijar arriba"}
            onClick={() => acciones.alternarFijada(props.sesion.id)}
          >
            <IconoApp trazo="fijar" mac="Pin" tamano={14} />
          </Boton>
          <Boton
            variante="icono"
            activo={editorAbierto()}
            titulo="Etiquetas de la sesión"
            onClick={() => acciones.alternarEditorEtiqueta(props.sesion.id)}
          >
            <IconoApp trazo="etiqueta" mac="Tag" tamano={14} />
          </Boton>
          <Show when={props.manual}>
            <Boton
              variante="icono"
              clase="boton-agarre"
              titulo="Arrastrar para ordenar (↑/↓ con el teclado)"
              onPointerDown={(evento) => props.onArrastre(evento, props.sesion)}
              onKeyDown={teclaAgarre}
            >
              <IconoApp trazo="agarre" tamano={14} />
            </Boton>
          </Show>
        </div>
      </div>
      <Show when={etiquetas().length > 0 && !editorAbierto()}>
        <div class="sesion-etiquetas">
          <For each={etiquetas()}>{(etiqueta) => <span class="chip-etiqueta">{etiqueta}</span>}</For>
        </div>
      </Show>
      <Show when={editorAbierto()}>
        <EditorEtiquetas sesionId={props.sesion.id} />
      </Show>
    </div>
  );
}

/** Lista de sesiones con grupos (Fijadas, Estado) y arrastre en orden Manual. */
function ListaSesiones() {
  const [arrastrando, setArrastrando] = createSignal<string | null>(null);
  const manual = (): boolean => estado.preferenciasOrden.orden === "manual";

  function iniciarArrastre(evento: PointerEvent, sesion: Sesion): void {
    if (evento.button !== 0) return;
    evento.preventDefault();
    setArrastrando(sesion.id);
    const mover = (ev: PointerEvent): void => {
      const bajo = document.elementFromPoint(ev.clientX, ev.clientY);
      const fila = bajo instanceof Element ? bajo.closest(".fila-sesion[data-sesion-id]") : null;
      const destino = fila !== null ? fila.getAttribute("data-sesion-id") : null;
      if (destino === null || destino === sesion.id) return;
      const caja = fila !== null ? fila.getBoundingClientRect() : null;
      const despues = caja !== null && ev.clientY > caja.top + caja.height / 2;
      acciones.moverSesionAntes(sesion.id, destino, despues);
    };
    const soltar = (): void => {
      setArrastrando(null);
      window.removeEventListener("pointermove", mover);
      window.removeEventListener("pointerup", soltar);
      window.removeEventListener("pointercancel", soltar);
    };
    window.addEventListener("pointermove", mover);
    window.addEventListener("pointerup", soltar);
    window.addEventListener("pointercancel", soltar);
  }

  return (
    <div class="lista-lateral lista-sesiones">
      <For each={gruposVisibles()}>
        {(grupo) => (
          <div class="grupo-sesiones" data-grupo={grupo.clave}>
            <Show when={grupo.titulo.length > 0}>
              <h3 class="grupo-titulo">{grupo.titulo}</h3>
            </Show>
            <For each={grupo.sesiones}>
              {(sesion) => (
                <FilaSesion
                  sesion={sesion}
                  manual={manual()}
                  arrastrando={arrastrando()}
                  onArrastre={iniciarArrastre}
                />
              )}
            </For>
          </div>
        )}
      </For>
      <Show when={gruposVisibles().length === 0}>
        <p class="texto-tenue">Sin sesiones que coincidan.</p>
      </Show>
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
        <div class="cabecera-bloque">
          <h2 class="titulo-bloque">Sesiones</h2>
          <Boton
            variante="icono"
            clase="boton-orden"
            activo={estado.menuOrdenAbierto}
            titulo="Ordenar y agrupar sesiones"
            onClick={() => acciones.alternarMenuOrden()}
          >
            <IconoApp trazo="ordenar" mac="ListOrdered" tamano={14} />
          </Boton>
        </div>
        <Show when={estado.menuOrdenAbierto}>
          <SelectorOrden />
        </Show>
        <ListaSesiones />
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
