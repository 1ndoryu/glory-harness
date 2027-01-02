import { createEffect, createMemo, createSignal, onCleanup } from "solid-js";
import type { EntradaBusqueda } from "../../api/tipos";
import { acciones, estado } from "../../estado/tienda";
import type { OpcionSugerencia } from "./SugerenciasComposer";
import {
  detectarPrefijo,
  filtrarComandos,
  insertarArchivo,
  quitarPrefijo,
  type ComandoComposer,
  type Prefijo,
} from "./sugerencias";

const RETRASO_ARCHIVOS_MS = 160;
const MAX_ARCHIVOS = 8;

export interface SugerenciasApi {
  abiertas: () => boolean;
  titulo: () => string;
  opciones: () => OpcionSugerencia[];
  activo: () => number;
  elegir: (indice: number) => void;
  alTecla: (evento: KeyboardEvent) => boolean;
}

function opcionesDeArchivo(archivos: EntradaBusqueda[], error: string | null): OpcionSugerencia[] {
  if (error !== null) return [{ id: "error", etiqueta: "sin resultados", detalle: error }];
  return archivos.map((a) => ({
    id: a.ruta,
    etiqueta: "@" + a.ruta,
    detalle: a.tipo + (a.tamano !== null ? " · " + a.tamano + " B" : ""),
  }));
}

/** Búsqueda debounced de archivos del workspace para el prefijo `@`. */
function useArchivos(prefijo: () => Prefijo | null) {
  const [archivos, setArchivos] = createSignal<EntradaBusqueda[]>([]);
  const [errorArchivo, setErrorArchivo] = createSignal<string | null>(null);
  createEffect(() => {
    const p = prefijo();
    if (p === null || p.tipo !== "archivo" || p.consulta.trim().length === 0) {
      setArchivos([]);
      setErrorArchivo(null);
      return;
    }
    const consulta = p.consulta.trim();
    const temporizador = window.setTimeout(() => {
      void acciones
        .buscarArchivos(consulta)
        .then((entradas) => {
          setArchivos(entradas.slice(0, MAX_ARCHIVOS));
          setErrorArchivo(null);
        })
        .catch((error: unknown) => {
          setArchivos([]);
          setErrorArchivo(error instanceof Error ? error.message : String(error));
        });
    }, RETRASO_ARCHIVOS_MS);
    onCleanup(() => window.clearTimeout(temporizador));
  });
  return { archivos, setArchivos, errorArchivo };
}

interface EstadoTecla {
  total: number;
  indice: number;
  prefijo: Prefijo | null;
  texto: string;
  setIndice: (fn: (actual: number) => number) => void;
  setTexto: (valor: string) => void;
  elegir: (posicion: number) => void;
}

/** Teclas de la lista abierta: flechas mueven, Tab/Enter eligen, Esc quita el prefijo. */
function teclaSugerencia(evento: KeyboardEvent, s: EstadoTecla): boolean {
  if (s.total === 0) return false;
  if (evento.key === "ArrowDown" || evento.key === "ArrowUp") {
    evento.preventDefault();
    const paso = evento.key === "ArrowDown" ? 1 : s.total - 1;
    s.setIndice((actual) => (actual + paso) % s.total);
    return true;
  }
  if (evento.key === "Tab" || evento.key === "Enter") {
    evento.preventDefault();
    evento.stopPropagation();
    s.elegir(Math.min(s.indice, s.total - 1));
    return true;
  }
  if (evento.key === "Escape" && s.prefijo !== null) {
    evento.preventDefault();
    evento.stopPropagation();
    s.setTexto(quitarPrefijo(s.texto, s.prefijo));
    s.setIndice(() => 0);
    return true;
  }
  return false;
}

/** Sugerencias de `/` (comandos) y `@` (archivos del workspace) del composer. */
export function useSugerencias(texto: () => string, setTexto: (valor: string) => void): SugerenciasApi {
  const [indice, setIndice] = createSignal(0);
  const prefijo = createMemo(() => detectarPrefijo(texto(), texto().length));
  const { archivos, setArchivos, errorArchivo } = useArchivos(prefijo);
  const comandos = createMemo<ComandoComposer[]>(() => {
    const p = prefijo();
    return p !== null && p.tipo === "comando" ? filtrarComandos(p.consulta, estado.comandos) : [];
  });
  createEffect(() => {
    prefijo();
    setIndice(0);
  });
  const opciones = createMemo<OpcionSugerencia[]>(() => {
    const p = prefijo();
    if (p === null) return [];
    if (p.tipo === "comando") {
      return comandos().map((c) => ({ id: c.id, etiqueta: c.etiqueta, detalle: c.detalle }));
    }
    if (p.consulta.trim().length === 0) return [];
    return opcionesDeArchivo(archivos(), errorArchivo());
  });
  const elegir = (posicion: number) => {
    const p = prefijo();
    const item = opciones()[posicion];
    if (p === null || item === undefined) return;
    if (p.tipo === "comando") {
      const comando = comandos()[posicion];
      setIndice(0);
      /* [V107] Personalizado: se inserta `/nombre ` para escribir argumentos. */
      if (comando?.insertar === true) {
        setTexto(comando.etiqueta + " ");
        return;
      }
      setTexto("");
      comando?.ejecutar();
      return;
    }
    if (item.id === "error") return;
    setTexto(insertarArchivo(texto(), p, item.id));
    setArchivos([]);
    setIndice(0);
  };
  const alTecla = (evento: KeyboardEvent): boolean =>
    teclaSugerencia(evento, {
      total: opciones().length,
      indice: indice(),
      prefijo: prefijo(),
      texto: texto(),
      setIndice,
      setTexto,
      elegir,
    });
  return {
    abiertas: () => opciones().length > 0,
    titulo: () => (prefijo()?.tipo === "comando" ? "comandos" : "archivos del workspace"),
    opciones,
    activo: () => indice(),
    elegir,
    alTecla,
  };
}
