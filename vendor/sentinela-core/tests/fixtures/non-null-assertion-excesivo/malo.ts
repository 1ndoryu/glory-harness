// [por que] Siete `!` seguidos: ya no se comprueba nada, solo se apaga el compilador.
export function pintar(estado: Record<string, { valor: number } | undefined>) {
  const a = estado.uno!.valor;
  const b = estado.dos!.valor;
  const c = estado.tres!.valor;
  const d = estado.cuatro!.valor;
  const e = estado.cinco!.valor;
  const f = estado.seis!.valor;
  const g = estado.siete!.valor;
  return a + b + c + d + e + f + g;
}
