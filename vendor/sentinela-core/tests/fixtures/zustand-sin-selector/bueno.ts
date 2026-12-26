// [por que] El selector suscribe solo al campo que se usa.
import { useTiendaStore } from "./tienda";

export function contador(): number {
  return useTiendaStore((s) => s.total);
}
