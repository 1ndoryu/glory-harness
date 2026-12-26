export function subir(tipo: string): string {
  return tipo === "image/png" ? "png" : "otro";
}
