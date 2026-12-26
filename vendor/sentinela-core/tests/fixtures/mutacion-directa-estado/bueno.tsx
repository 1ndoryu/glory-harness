// [por que] Un array nuevo cambia la referencia y React sí repinta.
import { useState } from "react";

export function Lista() {
  const [items, setItems] = useState<string[]>([]);
  const agregar = (x: string) => setItems((prev) => [...prev, x]);
  return <button onClick={() => agregar("a")}>{items.length}</button>;
}
