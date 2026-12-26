// [por que] Sin selector, cualquier campo del store repinta este componente.
import { useTiendaStore } from "./tienda";

export function contador(): number {
  const tienda = useTiendaStore();
  return tienda.total;
}
