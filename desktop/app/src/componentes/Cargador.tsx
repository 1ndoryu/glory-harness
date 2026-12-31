/**
 * Indicador de carga circular de 16 px (loader-v2 de opencode, 24CA-2 F3b-3):
 * pista al 20 % y arco girando a 900 ms; el color y la animación salen de
 * opencode.css para no tocar los temas WANDORI-OS.
 */
export interface CargadorProps {
  tamano?: number;
}

export function Cargador(props: CargadorProps) {
  const tamano = (): number => props.tamano ?? 16;
  return (
    <svg
      class="cargador"
      viewBox="0 0 16 16"
      width={tamano()}
      height={tamano()}
      fill="none"
      stroke="currentColor"
      stroke-width="1.5"
      aria-hidden="true"
    >
      <circle class="cargador-fondo" cx="8" cy="8" r="6" />
      <circle class="cargador-arco" cx="8" cy="8" r="6" stroke-linecap="round" stroke-dasharray="9 29" />
    </svg>
  );
}
