import { For, Show, type JSX } from "solid-js";
import type {
  AjustesVista,
  HookPreCompactVista,
  ProveedorModelo,
  ReglaPermisoVista,
  ServidorMcpVista,
} from "../api/tipos";
import { ORDEN_TEMAS, type TemaApp } from "../estado/tema";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";
import { PanelFlotante } from "./PanelFlotante";

const ETIQUETA_TEMA: Record<TemaApp, string> = {
  opencode: "opencode",
  claro: "claro",
  oscuro: "oscuro",
  analogico: "analógico",
};

const ATAJOS: Array<{ teclas: string; accion: string }> = [
  { teclas: "Ctrl+K", accion: "Paleta de comandos" },
  { teclas: "Ctrl+,", accion: "Abrir o cerrar Ajustes" },
  { teclas: "Tab", accion: "Cambiar modo (plan, predeterminado, autónomo)" },
  { teclas: "Enter", accion: "Enviar el mensaje" },
  { teclas: "Esc", accion: "Cerrar panel, paleta o cancelar el turno" },
  { teclas: "y / s / a / n", accion: "Responder una aprobación" },
  { teclas: "@", accion: "Buscar archivos del workspace" },
  { teclas: "/", accion: "Sugerencias de comandos" },
];

/** Proveedores con sus modelos; marca el que está activo en la sesión. */
function SeccionProveedores(props: { proveedores: ProveedorModelo[] }) {
  const provider = () => estado.seleccion?.provider ?? estado.meta.provider;
  const modelo = () => estado.seleccion?.modelo ?? estado.meta.modelo;
  const razonamiento = () => estado.seleccion?.razonamiento ?? null;
  return (
    <section class="ajuste-seccion" data-seccion="proveedores">
      <h3 class="ajuste-titulo">Proveedores y modelos</h3>
      <Show
        when={props.proveedores.length > 0}
        fallback={<p class="ajuste-vacio">Sin proveedores cargados.</p>}
      >
        <ul class="ajuste-lista">
          <For each={props.proveedores}>
            {(p) => (
              <li
                class="ajuste-proveedor"
                data-proveedor={p.id}
                data-disponible={p.claves > 0 ? "true" : "false"}
              >
                <div class="ajuste-fila">
                  <span class="ajuste-nombre">{p.id}</span>
                  <span class="ajuste-marca">{p.claves > 0 ? "clave lista" : "sin clave"}</span>
                </div>
                <div class="ajuste-modelos">
                  <For each={p.modelos}>
                    {(m) => (
                      <span
                        class="chip ajuste-modelo"
                        data-activo={provider() === p.id && modelo() === m ? "true" : "false"}
                      >
                        {m}
                      </span>
                    )}
                  </For>
                </div>
              </li>
            )}
          </For>
        </ul>
      </Show>
      <p class="ajuste-nota" data-rol="modelo-activo">
        Activo: {provider() ?? "auto"} / {modelo() ?? "auto"}
        {razonamiento() === null ? "" : ` · razonamiento ${razonamiento()}`}
      </p>
    </section>
  );
}

function FilaBandera(props: { etiqueta: string; activa: boolean }) {
  return (
    <li class="ajuste-bandera" data-activa={props.activa ? "true" : "false"}>
      <span class="ajuste-punto" data-encendido={props.activa ? "true" : "false"} />
      <span class="ajuste-nombre">{props.etiqueta}</span>
      <span class="ajuste-valor">{props.activa ? "sí" : "no"}</span>
    </li>
  );
}

/** `[sentinela]`: interruptor persistido, banderas vigentes y reglas. */
function SeccionSentinela(props: { ajustes: AjustesVista }) {
  const s = () => props.ajustes.sentinela;
  return (
    <section class="ajuste-seccion" data-seccion="sentinela">
      <h3 class="ajuste-titulo">[sentinela]</h3>
      <div
        class="ajuste-sentinela"
        data-habilitada={s().habilitada ? "true" : "false"}
        data-origen={props.ajustes.sentinela_origen}
      >
        <span class="ajuste-estado" data-rol="sentinela-estado">
          {s().habilitada ? "ON" : "OFF"}
        </span>
        <span class="ajuste-origen">origen: {props.ajustes.sentinela_origen}</span>
        <Boton
          variante="secundario"
          titulo={s().habilitada ? "Apagar [sentinela] en esta sesión" : "Encender [sentinela] en esta sesión"}
          atributos={{ "data-rol": "sentinela-interruptor" }}
          onClick={() => void acciones.fijarSentinela(!s().habilitada)}
        >
          {s().habilitada ? "Apagar" : "Encender"}
        </Boton>
      </div>
      <ul class="ajuste-lista">
        <FilaBandera etiqueta="Bloquear comandos peligrosos" activa={s().bloquear_comandos} />
        <FilaBandera etiqueta="Analizar escrituras" activa={s().analizar_escrituras} />
        <FilaBandera etiqueta="Aviso antes de terminar (pre_done)" activa={s().pre_done} />
        <FilaBandera etiqueta="Bloquear git destructivo" activa={s().bloquear_git_destructivo} />
        <FilaBandera etiqueta="Bloquear borrado de raíz" activa={s().bloquear_borrado_raiz} />
        <FilaBandera etiqueta="Bloquear tuberías al shell" activa={s().bloquear_pipas_shell} />
      </ul>
      <Show
        when={s().reglas.length > 0}
        fallback={<p class="ajuste-vacio">Sin reglas de comando configuradas.</p>}
      >
        <ul class="ajuste-lista">
          <For each={s().reglas}>
            {(r) => (
              <li class="ajuste-regla-sentinela" data-binario={r.binario}>
                <span class="ajuste-nombre">{r.binario}</span>
                <span class="ajuste-detalle">{r.motivo}</span>
                <span class="ajuste-sugerencia">→ {r.sugerencia}</span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

/** Reglas «Siempre» guardadas en la BD, con opción de quitarlas. */
function SeccionPermisos(props: { permisos: ReglaPermisoVista[] }) {
  return (
    <section class="ajuste-seccion" data-seccion="permisos">
      <h3 class="ajuste-titulo">Permisos guardados</h3>
      <Show
        when={props.permisos.length > 0}
        fallback={<p class="ajuste-vacio">Sin reglas guardadas: las aprobaciones «Siempre» aparecen aquí.</p>}
      >
        <ul class="ajuste-lista">
          <For each={props.permisos}>
            {(r) => (
              <li class="ajuste-permiso" data-categoria={r.categoria} data-accion={r.accion}>
                <span class="ajuste-chip-accion">{r.accion}</span>
                <span class="ajuste-nombre">{r.categoria}</span>
                <span class="ajuste-patron">{r.patron}</span>
                <Boton
                  variante="fantasma"
                  titulo={`Quitar la regla ${r.categoria} ${r.patron}`}
                  atributos={{ "data-rol": "quitar-permiso" }}
                  onClick={() => void acciones.quitarPermiso(r.categoria, r.patron)}
                >
                  Quitar
                </Boton>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

function SeccionHooks(props: { hook: HookPreCompactVista | null }) {
  return (
    <section class="ajuste-seccion" data-seccion="hooks">
      <h3 class="ajuste-titulo">Hooks</h3>
      <Show when={props.hook} fallback={<p class="ajuste-vacio">Sin hooks configurados.</p>}>
        {(hook) => (
          <p class="ajuste-hook" data-rol="hook-pre-compact">
            <span class="ajuste-etiqueta">pre-compact</span>
            <span class="ajuste-codigo">
              {hook().comando} {hook().args.join(" ")}
            </span>
            <span class="ajuste-detalle">
              timeout {hook().timeout_ms === 0 ? "por defecto" : `${hook().timeout_ms} ms`}
            </span>
          </p>
        )}
      </Show>
    </section>
  );
}

function SeccionMcp(props: { mcp: ServidorMcpVista[]; error: string | null }) {
  return (
    <section class="ajuste-seccion" data-seccion="mcp">
      <h3 class="ajuste-titulo">Servidores MCP</h3>
      <Show when={props.error}>{(error) => <p class="ajuste-error">{error()}</p>}</Show>
      <Show
        when={props.mcp.length > 0}
        fallback={<p class="ajuste-vacio">Sin servidores MCP configurados (GLORY_MCP_CONFIG).</p>}
      >
        <ul class="ajuste-lista">
          <For each={props.mcp}>
            {(servidor) => (
              <li class="ajuste-mcp" data-servidor={servidor.nombre}>
                <span class="ajuste-nombre">{servidor.nombre}</span>
                <span class="ajuste-codigo">
                  {servidor.comando} {servidor.argumentos.join(" ")}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

function SeccionMemorias(props: { memorias: AjustesVista["memorias"] }) {
  return (
    <section class="ajuste-seccion" data-seccion="memorias">
      <h3 class="ajuste-titulo">
        Memorias
        <span class="ajuste-cuenta">
          {props.memorias.ambito} · {props.memorias.total}
        </span>
      </h3>
      <Show
        when={props.memorias.entradas.length > 0}
        fallback={<p class="ajuste-vacio">Sin memorias en este ámbito.</p>}
      >
        <ul class="ajuste-lista">
          <For each={props.memorias.entradas}>
            {(m) => (
              <li class="ajuste-memoria" data-clave={m.clave}>
                <div class="ajuste-fila">
                  <span class="ajuste-nombre">{m.clave}</span>
                  <span class="ajuste-detalle">{m.usos} uso(s)</span>
                </div>
                <p class="ajuste-texto">{m.contenido}</p>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

function SeccionMeta(props: { texto: string | null }) {
  return (
    <section class="ajuste-seccion" data-seccion="meta">
      <h3 class="ajuste-titulo">Meta activa</h3>
      <Show
        when={props.texto}
        fallback={<p class="ajuste-vacio">Sin meta activa en esta conversación.</p>}
      >
        {(texto) => (
          <p class="ajuste-meta" data-rol="meta-activa">
            {texto()}
          </p>
        )}
      </Show>
    </section>
  );
}

function SeccionTema() {
  return (
    <section class="ajuste-seccion" data-seccion="tema">
      <h3 class="ajuste-titulo">Tema</h3>
      <div class="ajuste-temas" role="group" aria-label="Tema de la app">
        <For each={ORDEN_TEMAS}>
          {(tema) => (
            <Boton
              variante="chip"
              activo={estado.tema === tema}
              titulo={`Usar el tema ${ETIQUETA_TEMA[tema]}`}
              atributos={{ "data-tema-opcion": tema }}
              onClick={() => acciones.fijarTema(tema)}
            >
              {ETIQUETA_TEMA[tema]}
            </Boton>
          )}
        </For>
      </div>
    </section>
  );
}

function SeccionAtajos() {
  return (
    <section class="ajuste-seccion" data-seccion="atajos">
      <h3 class="ajuste-titulo">Atajos</h3>
      <ul class="ajuste-lista">
        <For each={ATAJOS}>
          {(atajo) => (
            <li class="ajuste-atajo">
              <kbd class="ajuste-teclas">{atajo.teclas}</kbd>
              <span class="ajuste-nombre">{atajo.accion}</span>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/** Aviso cuando el transporte no expone el agregado (Tauri). */
function AvisoSinEntorno(props: { cargado: boolean }): JSX.Element {
  return (
    <Show when={props.cargado}>
      <p class="ajuste-vacio" data-rol="ajustes-sin-entorno">
        El entorno (sentinela, permisos, hooks, MCP y memorias) solo se consulta en la versión web.
      </p>
    </Show>
  );
}

/** Secciones que dependen del backend (`GET /ajustes`). */
function CuerpoEntorno(props: { ajustes: AjustesVista | null; cargado: boolean }) {
  return (
    <Show when={props.ajustes} fallback={<AvisoSinEntorno cargado={props.cargado} />}>
      {(a) => (
        <>
          <SeccionSentinela ajustes={a()} />
          <SeccionPermisos permisos={a().permisos} />
          <SeccionHooks hook={a().hooks.pre_compact} />
          <SeccionMcp mcp={a().mcp} error={a().mcp_error} />
          <SeccionMemorias memorias={a().memorias} />
          <SeccionMeta texto={a().meta.texto} />
        </>
      )}
    </Show>
  );
}

/** [V101] Panel Ajustes (`24CA-1` C5) sobre el velo de la paleta. */
export function PanelAjustes() {
  return (
    <div class="ajustes-velo" onClick={() => acciones.cerrarAjustes()}>
      <div class="ajustes-caja" onClick={(evento) => evento.stopPropagation()}>
        <PanelFlotante clase="panel-ajustes" etiqueta="Ajustes de la sesión">
          <div class="ajuste-cabecera">
            <span class="ajuste-titulo-principal">Ajustes</span>
            <Boton
              variante="fantasma"
              titulo="Cerrar Ajustes (Esc)"
              atributos={{ "data-rol": "cerrar-ajustes" }}
              onClick={() => acciones.cerrarAjustes()}
            >
              Cerrar
            </Boton>
          </div>
          <div class="ajuste-cuerpo">
            <SeccionProveedores proveedores={estado.proveedores} />
            <CuerpoEntorno ajustes={estado.ajustes} cargado={estado.ajustesCargado} />
            <SeccionTema />
            <SeccionAtajos />
          </div>
        </PanelFlotante>
      </div>
    </div>
  );
}
