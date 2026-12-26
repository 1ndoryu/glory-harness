// [por que] Se retira el listener con la misma función que se registró.
import { emisor } from "./emisor";

export function conectar(): () => void {
  const alRecibir = (m: string) => console.warn(m);
  emisor.on("mensaje", alRecibir);
  return () => emisor.off("mensaje", alRecibir);
}
