import type { Reserva } from "./modelo.ts";

/**
 * Carga reservas desde líneas `sala,fecha,horas,responsable`.
 * Contrato completo en docs/contrato.md.
 */
export function cargarReservas(lineas: string[]): Reserva[] {
  void lineas;
  throw new Error("cargarReservas sin implementar");
}

/**
 * Formatea reservas como texto con cabecera.
 * Contrato completo en docs/contrato.md.
 */
export function formatearAgenda(reservas: Reserva[]): string {
  void reservas;
  throw new Error("formatearAgenda sin implementar");
}
