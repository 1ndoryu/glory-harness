import { createSignal, onCleanup, Show } from "solid-js";
import { Boton } from "./Boton";

export interface CopiarProps {
  texto: string;
  /** Texto del botón en reposo (por defecto «Copiar»). */
  etiqueta?: string;
  /** Descripción accesible y tooltip del botón. */
  titulo?: string;
  /** Clase extra para variantes (p. ej. dentro de la cabecera de un mensaje). */
  clase?: string;
}

/** Copia con la API moderna y, si el navegador la niega, con el respaldo clásico. */
async function copiarAlPortapapeles(texto: string): Promise<boolean> {
  try {
    if (window.isSecureContext && typeof navigator.clipboard?.writeText === "function") {
      await navigator.clipboard.writeText(texto);
      return true;
    }
  } catch {
    /* sin permiso o sin foco: se intenta el respaldo */
  }
  try {
    const area = document.createElement("textarea");
    area.value = texto;
    area.setAttribute("readonly", "");
    area.className = "copiar-trampa";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  } catch {
    return false;
  }
}

/** [V97] Botón «Copiar» con confirmación breve «Copiado» (C1). */
export function Copiar(props: CopiarProps) {
  const [copiado, setCopiado] = createSignal(false);
  let temporizador: number | undefined;
  onCleanup(() => window.clearTimeout(temporizador));
  const alPulsar = async (evento: MouseEvent): Promise<void> => {
    evento.stopPropagation();
    evento.preventDefault();
    const ok = await copiarAlPortapapeles(props.texto);
    if (!ok) return;
    setCopiado(true);
    window.clearTimeout(temporizador);
    temporizador = window.setTimeout(() => setCopiado(false), 1500);
  };
  return (
    <Boton
      variante="fantasma"
      clase={`copiar ${props.clase ?? ""}`.trim()}
      titulo={props.titulo ?? "Copiar"}
      atributos={{ "data-copiado": copiado() ? "si" : "no", "aria-label": props.titulo ?? "Copiar" }}
      onClick={(evento) => void alPulsar(evento)}
    >
      <Show when={copiado()} fallback={props.etiqueta ?? "Copiar"}>
        Copiado
      </Show>
    </Boton>
  );
}
