// Un mapa de variantes y una constante con el nombre de la clase: los dos carriers reales.
const claseVariante: Record<string, string> = {
  primario: 'claseVariante',
};

export const CLASE_TEXTO = 'texto-publica';

export function titulo(activo: boolean): string {
  return activo ? CLASE_TEXTO : '';
}
