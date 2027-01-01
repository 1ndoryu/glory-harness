import { createMemo, For, Show } from "solid-js";
import type { Alineacion, BloqueMd, FragmentoMd } from "../estado/markdown";
import { enLinea, parsearMarkdown } from "../estado/markdown";
import { resaltarCodigo, type TokenCodigo } from "../estado/resaltado";
import { Copiar } from "./Copiar";

/** Mensajes más largos que esto se pintan como texto plano (coste acotado). */
const MAX_MD = 60_000;

function Fragmento(props: { fragmento: FragmentoMd }) {
  const f = props.fragmento;
  if (f.tipo === "fuerte") return <strong>{f.texto}</strong>;
  if (f.tipo === "cursiva") return <em>{f.texto}</em>;
  if (f.tipo === "codigo") return <code class="md-codigo-linea">{f.texto}</code>;
  if (f.tipo === "enlace") {
    return (
      <a class="md-enlace" href={f.url} target="_blank" rel="noopener noreferrer" title={f.url}>
        {f.texto}
      </a>
    );
  }
  return <>{f.texto}</>;
}

function EnLinea(props: { texto: string }) {
  return (
    <For each={enLinea(props.texto)}>{(fragmento) => <Fragmento fragmento={fragmento} />}</For>
  );
}

function BloqueCodigo(props: { lenguaje: string; codigo: string }) {
  const tokens = createMemo<TokenCodigo[]>(() => resaltarCodigo(props.codigo, props.lenguaje));
  return (
    <div class="md-codigo">
      <div class="md-codigo-cabeza">
        <span class="md-lenguaje">{props.lenguaje.length > 0 ? props.lenguaje : "texto"}</span>
        <Copiar texto={props.codigo} etiqueta="Copiar código" titulo="Copiar código" clase="copiar-mini" />
      </div>
      <pre class="md-codigo-cuerpo">
        <code>
          <For each={tokens()}>{(t) => <span class={`tok-${t.clase}`}>{t.texto}</span>}</For>
        </code>
      </pre>
    </div>
  );
}

function Tabla(props: { bloque: Extract<BloqueMd, { tipo: "tabla" }> }) {
  const b = props.bloque;
  const alineacion = (i: number): Alineacion => b.alineacion[i] ?? "izq";
  return (
    <div class="md-tabla-envoltura">
      <table class="md-tabla">
        <thead>
          <tr>
            <For each={b.cabecera}>
              {(celda, i) => (
                <th data-alineacion={alineacion(i())}>
                  <EnLinea texto={celda} />
                </th>
              )}
            </For>
          </tr>
        </thead>
        <tbody>
          <For each={b.filas}>
            {(fila) => (
              <tr>
                <For each={fila}>
                  {(celda, i) => (
                    <td data-alineacion={alineacion(i())}>
                      <EnLinea texto={celda} />
                    </td>
                  )}
                </For>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  );
}

function Lista(props: { bloque: Extract<BloqueMd, { tipo: "lista" }> }) {
  const b = props.bloque;
  return (
    <Show when={b.ordenada} fallback={<ul class="md-lista"><Items items={b.items} /></ul>}>
      <ol class="md-lista">
        <Items items={b.items} />
      </ol>
    </Show>
  );
}

function Items(props: { items: string[] }) {
  return (
    <For each={props.items}>
      {(item) => (
        <li>
          <EnLinea texto={item} />
        </li>
      )}
    </For>
  );
}

function Bloque(props: { bloque: BloqueMd }) {
  const b = props.bloque;
  if (b.tipo === "parrafo") {
    return (
      <p class="md-parrafo">
        <EnLinea texto={b.texto} />
      </p>
    );
  }
  if (b.tipo === "titulo") {
    return (
      <div class="md-titulo" data-nivel={b.nivel}>
        <EnLinea texto={b.texto} />
      </div>
    );
  }
  if (b.tipo === "codigo") return <BloqueCodigo lenguaje={b.lenguaje} codigo={b.codigo} />;
  if (b.tipo === "tabla") return <Tabla bloque={b} />;
  if (b.tipo === "lista") return <Lista bloque={b} />;
  if (b.tipo === "cita") {
    return (
      <blockquote class="md-cita">
        <EnLinea texto={b.texto} />
      </blockquote>
    );
  }
  return <hr class="md-separador" />;
}

/** [V97] Render Markdown de un mensaje (C1): bloques + copiar código. */
export function Markdown(props: { texto: string }) {
  const bloques = createMemo(() => parsearMarkdown(props.texto));
  return (
    <Show when={props.texto.length <= MAX_MD} fallback={<pre class="bloque-codigo">{props.texto}</pre>}>
      <div class="md">
        <For each={bloques()}>{(bloque) => <Bloque bloque={bloque} />}</For>
      </div>
    </Show>
  );
}
