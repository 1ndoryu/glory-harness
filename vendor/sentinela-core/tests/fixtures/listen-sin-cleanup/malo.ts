// [por que] El emisor guarda un listener por cada apertura y nadie los retira.
import { emisor } from "./emisor";

export function conectar(): void {
  emisor.on("mensaje", (m: string) => console.warn(m));
}
