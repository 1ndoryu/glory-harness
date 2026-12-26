// [por que] `push` cambia el contenido sin cambiar la referencia: React no repinta.
import { useState } from "react";

export function Lista() {
  const [items, setItems] = useState<string[]>([]);
  const agregar = (x: string) => {
    items.push(x);
    setItems(items);
  };
  return <button onClick={() => agregar("a")}>{items.length}</button>;
}
