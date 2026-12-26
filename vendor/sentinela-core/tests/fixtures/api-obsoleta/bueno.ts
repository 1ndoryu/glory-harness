// [por que] `const` respeta el bloque y `slice` es la API vigente.
const nombre = "ana";
export function recorta(s: string): string {
  return s.slice(0, 3) + nombre;
}
