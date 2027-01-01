import { For, Show } from "solid-js";
import { lineasDiff, resumenDiff } from "../estado/diff";

function texto(valor: unknown): string {
  return typeof valor === "string" ? valor : "";
}

/** Diff unificado de un parche buscar→reemplazar (preview de la aprobación). */
function diffDeParche(ruta: string, buscar: string, reemplazar: string): string {
  const viejas = buscar.split("\n");
  const nuevas = reemplazar.split("\n");
  const lineas = [`--- a/${ruta}`, `+++ b/${ruta}`, `@@ -1,${viejas.length} +1,${nuevas.length} @@`];
  for (const linea of viejas) lineas.push(`-${linea}`);
  for (const linea of nuevas) lineas.push(`+${linea}`);
  return lineas.join("\n");
}

export interface PrevioAprobacionProps {
  tool: string;
  argumentos: Record<string, unknown>;
  /** Respaldo JSON (cuando no hay preview específico). */
  respaldo: string;
}

/** [V98] Preview de la acción antes de aprobar: comando, parche o escritura. */
export function PrevioAprobacion(props: PrevioAprobacionProps) {
  const comando = (): string => texto(props.argumentos.comando);
  const dir = (): string => texto(props.argumentos.dir);
  const ruta = (): string => texto(props.argumentos.ruta);
  const buscar = (): string => texto(props.argumentos.buscar);
  const reemplazar = (): string => texto(props.argumentos.reemplazar);
  const contenido = (): string => texto(props.argumentos.contenido);
  const esComando = (): boolean => comando().length > 0;
  const esParche = (): boolean => ruta().length > 0 && buscar().length > 0;
  const esEscritura = (): boolean => ruta().length > 0 && contenido().length > 0;
  const diff = (): string => diffDeParche(ruta(), buscar(), reemplazar());
  return (
    <div class="aprobacion-previo">
      <Show when={esComando()}>
        <pre class="bloque-codigo aprobacion-comando">
          <span class="aprobacion-prompt">$</span> {comando()}
          <Show when={dir().length > 0}>
            {"\n"}
            <span class="aprobacion-tenue">en {dir()}</span>
          </Show>
        </pre>
      </Show>
      <Show when={esParche()}>
        <div class="aprobacion-ruta">
          <span>{ruta()}</span>
          <span class="tarjeta-diff-resumen">{resumenDiff(diff())}</span>
        </div>
        <pre class="bloque-codigo bloque-diff">
          <For each={lineasDiff(diff())}>
            {(linea) => (
              <span class={`diff-linea diff-${linea.clase}`}>
                {linea.texto}
                {"\n"}
              </span>
            )}
          </For>
        </pre>
      </Show>
      <Show when={esEscritura()}>
        <div class="aprobacion-ruta">
          <span>{ruta()}</span>
        </div>
        <pre class="bloque-codigo bloque-diff">
          {contenido()
            .split("\n")
            .slice(0, 12)
            .map((linea) => `+${linea}`)
            .join("\n")}
        </pre>
      </Show>
      <Show when={!esComando() && !esParche() && !esEscritura()}>
        <pre class="bloque-codigo">{props.respaldo}</pre>
      </Show>
    </div>
  );
}
