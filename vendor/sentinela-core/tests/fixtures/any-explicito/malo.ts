// [por que] `any` desactiva el comprobador donde había un dato sin tipar.
export function procesar(datos: any): any {
  const lista = datos as any[];
  return lista.map((x: any) => x);
}
