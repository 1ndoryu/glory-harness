// [por que] El logger del proyecto es la salida legítima.
import { logger } from "../lib/logger";

export function guardar(x: number): number {
  logger.info("guardando", { x });
  return x;
}
