// [por que] Selectores atómicos: cada campo con su propia suscripción.
import { useTiendaStore } from "./tienda";

export function datos() {
  const total = useTiendaStore((s) => s.total);
  const items = useTiendaStore((s) => s.items);
  return { total, items };
}
