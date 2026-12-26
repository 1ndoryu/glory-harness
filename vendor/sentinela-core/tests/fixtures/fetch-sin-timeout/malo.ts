// [por que] Sin `signal`, un servidor mudo deja la petición viva para siempre.
export async function traer(url: string): Promise<string> {
  const r = await fetch(url);
  return r.text();
}
