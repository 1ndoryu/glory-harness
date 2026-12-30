import type { TransporteApp } from "./transporteApp";
import { crearTransporteMock } from "./transporteMock";

export type { TransporteApp } from "./transporteApp";

/** F0 usa el mock; F1 añade los adaptadores reales sin tocar componentes. */
export function crearTransporte(): TransporteApp {
  return crearTransporteMock();
}
