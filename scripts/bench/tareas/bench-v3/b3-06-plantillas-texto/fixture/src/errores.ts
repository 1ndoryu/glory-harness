import type { MotivoPlantilla } from "./modelo.ts";

export class ErrorPlantilla extends Error {
  readonly motivo: MotivoPlantilla;
  readonly posicion: number;

  constructor(motivo: MotivoPlantilla, posicion: number) {
    super(`${motivo} en ${posicion}`);
    this.name = "ErrorPlantilla";
    this.motivo = motivo;
    this.posicion = posicion;
  }
}
