import type { DatosPlantilla } from "./modelo.ts";

/**
 * Renderiza una plantilla con marcadores `{{nombre}}`.
 * Contrato completo en docs/contrato.md.
 */
export function renderizarPlantilla(plantilla: string, datos: DatosPlantilla): string {
  void plantilla;
  void datos;
  throw new Error("renderizarPlantilla sin implementar");
}

/**
 * Lista las claves usadas en una plantilla, en orden de primera aparición.
 * Contrato completo en docs/contrato.md.
 */
export function listarClaves(plantilla: string): string[] {
  void plantilla;
  throw new Error("listarClaves sin implementar");
}
