export class ErrorReserva extends Error {
  readonly linea: number;

  constructor(linea: number, detalle = "") {
    super(detalle ? `línea ${linea}: ${detalle}` : `línea ${linea}`);
    this.name = "ErrorReserva";
    this.linea = linea;
  }
}
