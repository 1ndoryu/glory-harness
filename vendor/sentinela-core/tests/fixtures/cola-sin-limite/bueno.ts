// [por que] Al llegar al tope se descarta lo más viejo: el proceso acota su memoria.
const pendientes: unknown[] = [];
const MAXIMO = 100;

export function encolar(item: unknown): void {
  pendientes.push(item);
  if (pendientes.length > MAXIMO) pendientes.shift();
}
