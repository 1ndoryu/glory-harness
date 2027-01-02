import type { ComandoPersonalizado } from "../../api/tipos";
import { acciones } from "../../estado/tienda";

/** Comando del composer disparado al elegir una sugerencia que empieza por `/`. */
export interface ComandoComposer {
  id: string;
  etiqueta: string;
  detalle: string;
  ejecutar: () => void;
  /** [V107] Comando personalizado: al elegirlo se inserta `/nombre ` para darle argumentos. */
  insertar?: boolean;
}

export const COMANDOS_COMPOSER: ComandoComposer[] = [
  {
    id: "compactar",
    etiqueta: "/compactar",
    detalle: "compacta el contexto de la sesión",
    ejecutar: () => void acciones.compactar(),
  },
  {
    id: "context",
    etiqueta: "/context",
    detalle: "desglose de contexto y umbral de auto-compactación",
    ejecutar: () => void acciones.alternarContexto(),
  },
  {
    id: "modelo",
    etiqueta: "/modelo",
    detalle: "elige proveedor, modelo y razonamiento",
    ejecutar: () => acciones.abrirSelectorModelo(),
  },
  {
    id: "plan",
    etiqueta: "/plan",
    detalle: "modo plan: propone sin aplicar cambios",
    ejecutar: () => void acciones.cambiarModo("plan"),
  },
  {
    id: "predeterminado",
    etiqueta: "/predeterminado",
    detalle: "modo predeterminado: pide permiso",
    ejecutar: () => void acciones.cambiarModo("predeterminado"),
  },
  {
    id: "autonomo",
    etiqueta: "/autonomo",
    detalle: "modo autónomo: aplica sin preguntar",
    ejecutar: () => void acciones.cambiarModo("autonomo"),
  },
  {
    id: "nueva",
    etiqueta: "/nueva",
    detalle: "crea una sesión nueva en el proyecto activo",
    ejecutar: () => void acciones.nuevaSesion(),
  },
  {
    id: "panel",
    etiqueta: "/panel",
    detalle: "abre o cierra el panel lateral",
    ejecutar: () => acciones.alternarPanel(),
  },
];

export interface Prefijo {
  tipo: "comando" | "archivo";
  consulta: string;
  inicio: number;
}

/** Detecta `/comando` al inicio del texto o `@archivo` en el último token. */
export function detectarPrefijo(texto: string, cursor: number): Prefijo | null {
  const antes = texto.slice(0, cursor);
  if (antes.startsWith("/") && !/\s/.test(antes)) {
    return { tipo: "comando", consulta: antes.slice(1), inicio: 0 };
  }
  const espacio = antes.lastIndexOf(" ");
  const inicio = espacio + 1;
  const token = antes.slice(inicio);
  if (token.startsWith("@")) {
    return { tipo: "archivo", consulta: token.slice(1), inicio };
  }
  return null;
}

/** [V107] Fijos de la app + comandos personalizados del workspace (`/nombre`). */
export function filtrarComandos(
  consulta: string,
  personalizados: readonly ComandoPersonalizado[] = [],
): ComandoComposer[] {
  const q = consulta.trim().toLowerCase();
  const fijos = q.length === 0 ? COMANDOS_COMPOSER : COMANDOS_COMPOSER.filter((c) => c.id.startsWith(q));
  const extras = personalizados
    .filter((c) => q.length === 0 || c.nombre.toLowerCase().startsWith(q))
    .map((c) => ({
      id: "personalizado:" + c.nombre,
      etiqueta: "/" + c.nombre,
      detalle: c.descripcion,
      ejecutar: () => undefined,
      insertar: true,
    }));
  return [...fijos, ...extras];
}

/** Reemplaza el token `@consulta` por `@ruta ` conservando el texto previo. */
export function insertarArchivo(texto: string, prefijo: Prefijo, ruta: string): string {
  const fin = prefijo.inicio + 1 + prefijo.consulta.length;
  const despues = texto.slice(fin).replace(/^\s/, "");
  return texto.slice(0, prefijo.inicio) + "@" + ruta + " " + despues;
}

/** Quita el prefijo activo (`/comando` o `@archivo`) del texto. */
export function quitarPrefijo(texto: string, prefijo: Prefijo): string {
  const fin = prefijo.inicio + 1 + prefijo.consulta.length;
  return texto.slice(0, prefijo.inicio) + texto.slice(fin).replace(/^\s/, "");
}
