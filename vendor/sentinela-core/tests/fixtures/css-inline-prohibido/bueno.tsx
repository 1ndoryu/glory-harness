// La única excepción: declarar un token en tiempo de ejecución, que el resto del CSS consume.
export function Medir(el: HTMLElement) {
  el.style.setProperty('--alto-panel', '320px');
}

export function Boton() {
  return <button className="boton-primario">Guardar</button>;
}
