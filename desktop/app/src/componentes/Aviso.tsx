import type { AvisoVista } from "../api/tipos";
import { Boton } from "./Boton";

export interface AvisoProps {
  aviso: AvisoVista;
  onCerrar: () => void;
}

export function Aviso(props: AvisoProps) {
  return (
    <div class="aviso" data-tipo={props.aviso.tipo}>
      <span class="aviso-texto">{props.aviso.texto}</span>
      <Boton variante="fantasma" titulo="Cerrar aviso" onClick={() => props.onCerrar()}>
        ×
      </Boton>
    </div>
  );
}
