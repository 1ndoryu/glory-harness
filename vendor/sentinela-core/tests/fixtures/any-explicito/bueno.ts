// [por que] `unknown` obliga a estrechar el tipo antes de usarlo.
export function procesar(datos: unknown): string[] {
  if (!Array.isArray(datos)) return [];
  return datos.filter((x): x is string => typeof x === "string");
}
