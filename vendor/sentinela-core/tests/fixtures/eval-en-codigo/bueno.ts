export function calcular(texto: string): unknown {
  // Bueno: se interpreta como dato, no como código.
  return JSON.parse(texto);
}

export const operaciones: Record<string, (a: number, b: number) => number> = {
  sumar: (a, b) => a + b,
};
