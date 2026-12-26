// [por que] `var` se iza y `.substr` corta distinto con índices negativos.
var nombre = "ana";
export function recorta(s: string): string {
  return s.substr(0, 3);
}
