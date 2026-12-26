// [por que] Un reducer agrupa el estado que cambia junto.
import { useReducer } from "react";

export function Panel() {
  const [estado, enviar] = useReducer((s: number, d: number) => s + d, 0);
  return <div onClick={() => enviar(1)}>{estado}</div>;
}
