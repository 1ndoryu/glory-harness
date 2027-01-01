import { createEffect, createMemo, For, Show } from "solid-js";
import type { EntradaChat, PieTurno as PieTurnoDatos } from "../estado/linea";
import { construirLinea } from "../estado/linea";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";
import { Cargador } from "./Cargador";
import { Composer } from "./Composer";
import { Copiar } from "./Copiar";
import { Markdown } from "./Markdown";
import { TarjetaTool } from "./TarjetaTool";

/** Número corto con sufijo k (mismo formato que el pie legacy). */
function tokensCortos(n: number): string {
  if (!Number.isFinite(n) || n <= 0) return "0";
  if (n < 1000) return String(Math.round(n));
  return `${Math.floor(n / 1000)}k`;
}

/** Hora local `HH:MM` de una fecha ISO; vacío si falta o no parsea. */
function horaCorta(iso: string | null): string {
  if (iso === null) return "";
  const fecha = new Date(iso);
  if (Number.isNaN(fecha.getTime())) return "";
  return fecha.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

/** Pie de uso y modelo de una respuesta persistida (tokens, modelo, hora). */
function PieTurno(props: { pie: PieTurnoDatos }) {
  const hayTokens = (): boolean => props.pie.prompt > 0 || props.pie.completacion > 0;
  const modelo = (): string => props.pie.modelo ?? "";
  const hora = (): string => horaCorta(props.pie.creadoEn);
  return (
    <div class="pie-turno">
      <Show when={hayTokens()}>
        <span class="pie-tokens">
          {tokensCortos(props.pie.prompt)} → {tokensCortos(props.pie.completacion)}
        </span>
      </Show>
      <Show when={modelo().length > 0}>
        <span class="pie-modelo" title={modelo()}>
          {modelo().split("/").pop() ?? modelo()}
        </span>
      </Show>
      <Show when={hora().length > 0}>
        <span class="pie-hora" title={props.pie.creadoEn ?? ""}>
          {hora()}
        </span>
      </Show>
    </div>
  );
}

/** Una fila del chat según el tipo de entrada de la línea ordenada. */
function FilaEntrada(props: { entrada: EntradaChat }) {
  const entrada = props.entrada;
  if (entrada.tipo === "mensaje") {
    const mensaje = entrada.mensaje;
    return (
      <article class="mensaje" data-rol={mensaje.rol}>
        <Show when={mensaje.razonamiento.length > 0}>
          <details class="razonamiento">
            <summary>Razonamiento</summary>
            <pre class="bloque-codigo">{mensaje.razonamiento}</pre>
          </details>
        </Show>
        <div class="mensaje-texto">
          <Markdown texto={mensaje.texto} />
          <Show when={mensaje.enCurso}>
            <span class="cursor-turno">▍</span>
          </Show>
        </div>
        <Show when={!mensaje.enCurso && mensaje.texto.length > 0}>
          <div class="mensaje-pie">
            <Copiar texto={mensaje.texto} etiqueta="Copiar mensaje" titulo="Copiar mensaje" clase="copiar-mini" />
          </div>
        </Show>
        <Show when={!mensaje.enCurso && mensaje.rebobinable === true}>
          <div class="mensaje-pie mensaje-pie-usuario">
            <Boton
              variante="fantasma"
              clase="copiar copiar-mini"
              titulo="Rebobinar la conversación hasta aquí"
              atributos={{ "data-accion": "rebobinar" }}
              onClick={() => void acciones.rebobinar(mensaje.id, false)}
            >
              Rebobinar
            </Boton>
            <Boton
              variante="fantasma"
              clase="copiar copiar-mini"
              titulo="Rebobinar y editar este mensaje"
              atributos={{ "data-accion": "editar-mensaje" }}
              onClick={() => void acciones.rebobinar(mensaje.id, true)}
            >
              Editar
            </Boton>
          </div>
        </Show>
      </article>
    );
  }
  if (entrada.tipo === "tool") return <TarjetaTool tool={entrada.tool} />;
  return <PieTurno pie={entrada.pie} />;
}

export function Chat() {
  let fin: HTMLDivElement | undefined;
  const cache = new Map<string, EntradaChat>();
  const linea = createMemo(() => construirLinea(estado.mensajes, estado.tools, estado.usosTurno, cache));
  createEffect(() => {
    const total =
      estado.mensajes.reduce((n, m) => n + m.texto.length + m.razonamiento.length, 0) + estado.tools.length;
    if (total > 0) fin?.scrollIntoView({ block: "end" });
  });
  return (
    <section class="chat" aria-label="Conversación">
      <Show when={estado.cargando}>
        <div class="chat-vacio">
          <Cargador />
          <p class="texto-tenue">Cargando…</p>
        </div>
      </Show>
      <Show when={!estado.cargando && estado.sesionActivaId === null}>
        <div class="chat-vacio">
          <p class="vacio-titulo">Sin sesión activa</p>
          <p class="texto-tenue">Elige un proyecto en la barra lateral y crea una sesión.</p>
        </div>
      </Show>
      <Show when={!estado.cargando && estado.sesionActivaId !== null}>
        <div class="chat-lista">
          <Show when={estado.mensajes.length === 0 && estado.tools.length === 0}>
            <div class="chat-vacio">
              <p class="vacio-titulo">Escribe un mensaje para empezar</p>
              <p class="texto-tenue">
                Enter envía · Shift+Enter salto de línea · Tab cambia el modo · Ctrl+K abre la paleta
              </p>
            </div>
          </Show>
          <For each={linea()}>{(entrada) => <FilaEntrada entrada={entrada} />}</For>
          <div ref={fin} class="chat-fin" />
        </div>
        <Composer />
      </Show>
    </section>
  );
}
