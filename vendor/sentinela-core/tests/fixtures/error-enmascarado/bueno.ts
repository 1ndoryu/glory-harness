export function listar(): unknown[] {
  try {
    return leer();
  } catch (e) {
    throw e;
  }
}
