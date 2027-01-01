import { For, Show } from "solid-js";
import type { ContextoVista } from "../api/tipos";
import { acciones, estado } from "../estado/tienda";
import { Boton } from "./Boton";
import { PanelFlotante } from "./PanelFlotante";

/** Umbrales ofrecidos (%): todos ≥ piso 75% del core, así el efectivo coincide. */
const UMBRALES = [75, 80, 85, 90, 95];
const ANCHO_BARRA = 100;
const ALTO_BARRA = 8;

interface FilaContexto {
  clave: string;
  etiqueta: string;
  tokens: number;
  clase: string;
}

interface SegmentoBarra extends FilaContexto {
  inicio: number;
  ancho: number;
}

function filas(ctx: ContextoVista): FilaContexto[] {
  return [
    { clave: "system", etiqueta: "System prompt", tokens: ctx.system_instrucciones, clase: "ctx-system" },
    { clave: "tools", etiqueta: "Definiciones de tools", tokens: ctx.definiciones_tools, clase: "ctx-tools" },
    { clave: "mensajes", etiqueta: "Mensajes", tokens: ctx.mensajes, clase: "ctx-mensajes" },
    { clave: "resultados", etiqueta: "Resultados de tools", tokens: ctx.resultados_tools, clase: "ctx-resultados" },
  ];
}

function segmentos(ctx: ContextoVista): SegmentoBarra[] {
  const total = Math.max(ctx.max_ventana, 1);
  let acumulado = 0;
  return filas(ctx).map((fila) => {
    const inicio = acumulado;
    const ancho = Math.max(0, (fila.tokens / total) * ANCHO_BARRA);
    acumulado += ancho;
    return { ...fila, inicio, ancho };
  });
}

function formatoNumero(n: number): string {
  return Math.round(n).toLocaleString("es-VE");
}

function umbralActivo(ctx: ContextoVista): number {
  return Math.round((ctx.pct_compactar ?? 0.8) * 100);
}

function umbralEfectivo(ctx: ContextoVista): number {
  return ctx.umbral_pct === null ? umbralActivo(ctx) : Math.round(ctx.umbral_pct);
}

/** Barra apilada de la ventana: un segmento por sección (SVG, sin estilos inline). */
function BarraContexto(props: { ctx: ContextoVista }) {
  return (
    <svg
      class="contexto-barra"
      viewBox={`0 0 ${ANCHO_BARRA} ${ALTO_BARRA}`}
      preserveAspectRatio="none"
      role="img"
      aria-label="Ocupación de la ventana de contexto por sección"
    >
      <For each={segmentos(props.ctx)}>
        {(seg) => (
          <rect
            class={`contexto-segmento ${seg.clase}`}
            x={seg.inicio}
            y="0"
            width={seg.ancho}
            height={ALTO_BARRA}
          />
        )}
      </For>
    </svg>
  );
}

/** Filas del desglose con su color, tokens y la reserva de salida. */
function ListaDesglose(props: { ctx: ContextoVista }) {
  return (
    <ul class="contexto-desglose">
      <For each={filas(props.ctx)}>
        {(fila) => (
          <li class="contexto-fila">
            <span class={`contexto-punto ${fila.clase}`} />
            <span class="contexto-nombre">{fila.etiqueta}</span>
            <span class="contexto-tokens">{formatoNumero(fila.tokens)} tok</span>
          </li>
        )}
      </For>
      <li class="contexto-fila contexto-fila-reserva">
        <span class="contexto-punto ctx-reserva" />
        <span class="contexto-nombre">Reservado para respuesta</span>
        <span class="contexto-tokens">{formatoNumero(props.ctx.reserva_salida)} tok</span>
      </li>
    </ul>
  );
}

/** Selector del umbral de auto-compactación (75..95%). */
function SelectorUmbral(props: { ctx: ContextoVista }) {
  return (
    <div class="contexto-umbral">
      <span class="contexto-umbral-etiqueta">Auto-compactar al {umbralEfectivo(props.ctx)}%</span>
      <div class="contexto-umbral-opciones" role="group" aria-label="Umbral de auto-compactación">
        <For each={UMBRALES}>
          {(pct) => (
            <Boton
              variante="chip"
              activo={umbralActivo(props.ctx) === pct}
              titulo={`Auto-compactar al ${pct}% de la ventana`}
              onClick={() => void acciones.cambiarPctCompactar(pct / 100)}
            >
              {pct}%
            </Boton>
          )}
        </For>
      </div>
    </div>
  );
}

/** [V99] Panel `/context`: desglose de la ventana y umbral de auto-compactación. */
export function PanelContexto() {
  return (
    <PanelFlotante clase="panel-contexto" etiqueta="Contexto de la sesión">
      <div class="panel-contexto-cabecera">
        <span class="panel-contexto-titulo">Contexto</span>
        <Boton variante="fantasma" titulo="Cerrar el panel de contexto" onClick={() => acciones.cerrarContexto()}>
          Cerrar
        </Boton>
      </div>
      <Show
        when={estado.contexto}
        fallback={<p class="panel-contexto-vacio">Sin medición todavía: envía un mensaje o compacta.</p>}
      >
        {(ctx) => (
          <>
            <BarraContexto ctx={ctx()} />
            <ListaDesglose ctx={ctx()} />
            <div class="contexto-totales">
              <span>
                {formatoNumero(ctx().total_entrada)} de {formatoNumero(ctx().max_ventana)} tokens
              </span>
              <span class="contexto-ocupacion">{Math.round(ctx().ocupacion_pct)}% usado</span>
            </div>
            <SelectorUmbral ctx={ctx()} />
          </>
        )}
      </Show>
    </PanelFlotante>
  );
}
