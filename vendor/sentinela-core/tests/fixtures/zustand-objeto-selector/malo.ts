// [por que] El objeto literal tiene referencia nueva en cada pasada: repintado infinito.
import { useTiendaStore } from "./tienda";

export function datos() {
  const { total, items } = useTiendaStore((s) => ({ total: s.total, items: s.items }));
  return { total, items };
}
