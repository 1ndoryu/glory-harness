export interface AreaTextoProps {
  valor: string;
  onCambio: (valor: string) => void;
  onSubmit?: () => void;
  onTecla?: (evento: KeyboardEvent) => void;
  placeholder?: string;
  filas?: number;
  autoFoco?: boolean;
  etiqueta?: string;
  clase?: string;
  dataRol?: string;
}

/** Único dueño de `<textarea>`: Enter envía, Shift+Enter hace salto de línea. */
export function AreaTexto(props: AreaTextoProps) {
  const alTeclear = (evento: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) => {
    props.onTecla?.(evento);
    if (evento.defaultPrevented) return;
    if (evento.key === "Enter" && !evento.shiftKey && props.onSubmit !== undefined) {
      evento.preventDefault();
      props.onSubmit();
    }
  };
  return (
    <textarea
      class={props.clase ?? "area-texto"}
      data-rol={props.dataRol}
      rows={props.filas ?? 3}
      value={props.valor}
      placeholder={props.placeholder}
      aria-label={props.etiqueta ?? props.placeholder ?? "Texto"}
      autofocus={props.autoFoco === true}
      onInput={(evento) => props.onCambio(evento.currentTarget.value)}
      onKeyDown={alTeclear}
    />
  );
}
