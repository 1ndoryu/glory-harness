// [por que] La espera está acotada explícitamente.
export async function traer(url: string): Promise<string> {
  const r = await fetch(url, { signal: AbortSignal.timeout(5000) });
  return r.text();
}
