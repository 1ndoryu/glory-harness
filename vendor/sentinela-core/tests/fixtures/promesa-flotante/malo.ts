// [por que] Una promesa que nadie espera ni encadena pierde su rechazo en silencio.
async function cargar(url: string): Promise<void> {
  await Promise.resolve(url);
}

export function iniciar(): void {
  cargar("/api/datos");
}
