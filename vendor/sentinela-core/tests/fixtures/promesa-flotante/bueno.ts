// [por que] `await`, `void` y `.catch` dejan la promesa a la vista o con manejador.
async function cargar(url: string): Promise<void> {
  await Promise.resolve(url);
}

export async function iniciar(): Promise<void> {
  await cargar("/api/datos");
  void cargar("/api/otra");
  cargar("/api/tercera").catch(() => {});
  const pendiente = cargar("/api/cuarta");
  return pendiente;
}
