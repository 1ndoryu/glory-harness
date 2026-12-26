// [por que] Un rechazo sin manejador no deja rastro.
export function cargar(url: string): void {
  fetch(url)
    .then((r) => r.json())
    .then((datos) => guardar(datos));
}

function guardar(_datos: unknown): void {}
