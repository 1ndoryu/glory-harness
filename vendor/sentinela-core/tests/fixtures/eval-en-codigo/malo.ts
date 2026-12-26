export function calcular(texto: string): unknown {
  // Malo: el texto se ejecuta como programa.
  return eval(texto);
}

export const sumar = new Function('a', 'b', 'return a + b');
