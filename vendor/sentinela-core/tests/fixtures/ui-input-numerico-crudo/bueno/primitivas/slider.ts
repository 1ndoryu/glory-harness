// Testigo: la primitiva si puede crear el input nativo.
export function crearSlider(): HTMLElement {
  return h('input', { type: 'range', min: '0', max: '10' });
}
