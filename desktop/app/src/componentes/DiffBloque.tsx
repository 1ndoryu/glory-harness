import { For } from "solid-js";
import { lineasDiff } from "../estado/diff";

export interface DiffBloqueProps {
  diff: string;
  clase?: string;
}

/** [V100] Bloque de diff unificado reutilizable (tarjeta de tool y `Cambios`). */
export function DiffBloque(props: DiffBloqueProps) {
  const clase = (): string =>
    ["bloque-codigo", "bloque-diff", props.clase ?? ""].filter((c) => c.length > 0).join(" ");
  return (
    <pre class={clase()}>
      <For each={lineasDiff(props.diff)}>
        {(linea) => (
          <span class={`diff-linea diff-${linea.clase}`}>
            {linea.texto}
            {"\n"}
          </span>
        )}
      </For>
    </pre>
  );
}
