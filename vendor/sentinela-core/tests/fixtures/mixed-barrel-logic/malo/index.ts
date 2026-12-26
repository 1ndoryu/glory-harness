// [por que] Un barrel con lógica arrastra todo el módulo en cada import.
export * from "./boton";
export { Tarjeta } from "./tarjeta";

export function formatear(x: number): string {
  return String(x);
}
