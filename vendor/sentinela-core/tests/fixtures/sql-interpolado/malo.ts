export function buscar(id: string): string {
  return `SELECT nombre FROM usuarios WHERE id = ${id}`;
}
