// [por que] Un solo `!` tras comprobar es legítimo y no llega al tope.
export function primero(lista: { valor: number }[]): number {
  const encontrado = lista.find((x) => x.valor > 0);
  return encontrado!.valor;
}
