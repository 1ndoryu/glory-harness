// [por que] La cadena termina en un manejador de rechazo.
export async function cargar(url: string): Promise<unknown> {
  const r = await fetch(url);
  return r.json();
}
