export type MotivoNota = "campos" | "id" | "texto" | "etiquetas";

export class ErrorNota extends Error {
  readonly motivo: MotivoNota;
  readonly linea: number;

  constructor(motivo: MotivoNota, linea: number) {
    super(`${motivo} en ${linea}`);
    this.name = "ErrorNota";
    this.motivo = motivo;
    this.linea = linea;
  }
}
