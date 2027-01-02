//! [V99] Envío de turnos con cola y steer (`24CA-1` C3): mientras un turno
//! corre, los mensajes nuevos se encolan; al cerrar (done o error) se envía
//! el siguiente. «Enviar ahora» detiene el turno y pasa el mensaje al frente.

import { agregarAlHistorial, guardarHistorial } from "./historial";
import { conAviso, estado, setEstado, setError, siguienteId, transporte } from "./nucleo";

/** Tope de mensajes encolados: más allá se ignora el envío. */
const MAX_COLA = 20;

async function enviar(texto: string): Promise<void> {
  const limpio = texto.trim();
  const sesionId = estado.sesionActivaId;
  if (limpio.length === 0 || sesionId === null) return;
  if (estado.turnoActivo) {
    setEstado("cola", (actual) => (actual.length >= MAX_COLA ? actual : [...actual, limpio]));
    return;
  }
  /* [V107] Historial del composer: solo lo que se envía de verdad; lo encolado
   * entra al salir de la cola (evita duplicados en el recorrido ↑/↓). */
  setEstado("historialComposer", (actual) => {
    const nuevo = agregarAlHistorial(actual, limpio);
    guardarHistorial(nuevo);
    return nuevo;
  });
  setEstado("indiceHistorial", null);
  const id = siguienteId("u");
  const mensaje = { id, rol: "usuario" as const, texto: limpio, razonamiento: "", enCurso: false };
  setEstado("mensajes", (lista) => [...lista, mensaje]);
  setEstado("turnoActivo", true);
  setEstado("aviso", null);
  setEstado("aprobacion", null);
  setEstado("plan", null);
  try {
    const turnoId = await transporte.enviarTurno(sesionId, limpio, { modo: estado.modo });
    setEstado("turnoId", turnoId);
  } catch (error) {
    setEstado("turnoActivo", false);
    setError(error);
  }
}

/** Envía el primer mensaje de la cola cuando el turno anterior terminó. */
function siguienteDeCola(): void {
  const [primero, ...resto] = estado.cola;
  if (primero === undefined || estado.turnoActivo || estado.sesionActivaId === null) return;
  setEstado("cola", resto);
  void enviar(primero);
}

async function cancelar(): Promise<void> {
  const sesionId = estado.sesionActivaId;
  const turnoId = estado.turnoId;
  if (sesionId === null || turnoId === null) {
    setEstado("turnoActivo", false);
    return;
  }
  await conAviso(() => transporte.cancelarTurno(sesionId, turnoId));
  /* El evento de cierre puede haber llegado ya (y hasta arrancado el siguiente
   * de la cola): solo se limpia si sigue siendo el mismo turno. */
  if (estado.turnoId === turnoId) {
    setEstado("turnoActivo", false);
    setEstado("turnoId", null);
  }
}

/** Steer: detiene el turno actual y pasa el mensaje elegido al frente de la cola. */
async function detenerYEnviar(indice: number): Promise<void> {
  const item = estado.cola[indice];
  if (item === undefined) return;
  const sinItem = (actual: string[]): string[] => actual.filter((_, i) => i !== indice);
  if (!estado.turnoActivo) {
    setEstado("cola", sinItem);
    await enviar(item);
    return;
  }
  setEstado("cola", (actual) => [item, ...sinItem(actual)]);
  await cancelar();
}

function quitarDeCola(indice: number): void {
  setEstado("cola", (actual) => actual.filter((_, i) => i !== indice));
}

export const accionesCola = { enviar, cancelar, detenerYEnviar, quitarDeCola };
export { siguienteDeCola };
