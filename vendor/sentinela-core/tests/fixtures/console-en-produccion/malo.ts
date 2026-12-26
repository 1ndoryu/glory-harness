// [por que] Salida de depuración que se queda en el bundle.
export function guardar(x: number): number {
  console.log("guardando", x);
  console.debug("detalle", x * 2);
  return x;
}
