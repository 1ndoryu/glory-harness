/**
 * Tema de la app (24CA-1 F3a): los 3 temas de WANDORI-OS (`claro`, `oscuro`,
 * `analogico`) con su ciclo y su persistencia local. El tema se aplica como
 * `data-tema` en `<html>`; `claro` es el `:root` de tokens.css (sin atributo).
 */
export type TemaApp = "claro" | "oscuro" | "analogico";

export const ORDEN_TEMAS: readonly TemaApp[] = ["claro", "oscuro", "analogico"];
const CLAVE_TEMA = "glory-harness:tema";
/** Default `analogico`, igual que WANDORI-OS (el tema de los VST). */
const TEMA_POR_DEFECTO: TemaApp = "analogico";

export function esTema(valor: string | null): valor is TemaApp {
  return valor === "claro" || valor === "oscuro" || valor === "analogico";
}

/** Siguiente tema del ciclo claro → oscuro → analogico → claro. */
export function siguienteTema(tema: TemaApp): TemaApp {
  if (tema === "claro") return "oscuro";
  if (tema === "oscuro") return "analogico";
  return "claro";
}

/** Tema guardado en localStorage; default `analogico` si falta o es inválido. */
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
