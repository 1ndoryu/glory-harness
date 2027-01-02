/**
 * Tema de la app (24CA-1 F3a + 24CA-2): los 3 temas de WANDORI-OS (`claro`,
 * `oscuro`, `analogico`) y `opencode`, copiado de `oc-2` para la paridad
 * visual con opencode, con su ciclo y su persistencia local. El tema se aplica
 * como `data-tema` en `<html>`; `claro` es el `:root` de tokens.css (sin
 * atributo) y `opencode` elige claro u oscuro por prefers-color-scheme.
 */
import type { TemaVista } from "../api/tipos";

export type TemaApp = TemaVista;

export const ORDEN_TEMAS: readonly TemaApp[] = ["opencode", "claro", "oscuro", "analogico"];
const CLAVE_TEMA = "glory-harness:tema";
/** Default `opencode`: la paridad visual con opencode es el eje de la app. */
const TEMA_POR_DEFECTO: TemaApp = "opencode";

export function esTema(valor: string | null): valor is TemaApp {
  return valor === "opencode" || valor === "claro" || valor === "oscuro" || valor === "analogico";
}

/** Siguiente tema del ciclo opencode → claro → oscuro → analogico → opencode. */
export function siguienteTema(tema: TemaApp): TemaApp {
  if (tema === "opencode") return "claro";
  if (tema === "claro") return "oscuro";
  if (tema === "oscuro") return "analogico";
  return "opencode";
}

/** Tema guardado en localStorage; default `opencode` si falta o es inválido. */
export function temaGuardado(): TemaApp {
  try {
    const valor = localStorage.getItem(CLAVE_TEMA);
    return esTema(valor) ? valor : TEMA_POR_DEFECTO;
  } catch {
    return TEMA_POR_DEFECTO;
  }
}

/** Aplica el tema al documento (anti-flash: se llama antes de renderizar). */
export function aplicarTema(tema: TemaApp): void {
  const raiz = document.documentElement;
  if (tema === "claro") raiz.removeAttribute("data-tema");
  else raiz.setAttribute("data-tema", tema);
}

/** Guarda el tema elegido; sin almacenamiento (modo privado) queda solo en memoria. */
export function guardarTema(tema: TemaApp): void {
  try {
    localStorage.setItem(CLAVE_TEMA, tema);
  } catch {
    /* Sin localStorage el tema sigue vivo en el store hasta recargar. */
  }
}
