import type { AprobacionVista, DecisionAprobacion } from "../api/tipos";
import { Boton } from "./Boton";

export interface TarjetaAprobacionProps {
  aprobacion: AprobacionVista;
  onResponder: (decision: DecisionAprobacion) => void;
}

export function TarjetaAprobacion(props: TarjetaAprobacionProps) {
  return (
    <div class="aprobacion">
      <div class="aprobacion-cabeza">
        <span class="aprobacion-titulo">Permiso requerido</span>
        <span class="aprobacion-tool">{props.aprobacion.tool}</span>
        <span class="aprobacion-clase">{props.aprobacion.clasificacion}</span>
      </div>
      <pre class="bloque-codigo">{props.aprobacion.argumentos}</pre>
      <div class="aprobacion-acciones">
        <Boton variante="primario" titulo="Permitir esta vez (y)" onClick={() => props.onResponder("permitir")}>
          Permitir (y)
        </Boton>
        <Boton variante="secundario" titulo="Permitir siempre (a)" onClick={() => props.onResponder("permitir_siempre")}>
          Siempre (a)
        </Boton>
        <Boton variante="peligro" titulo="Rechazar (n)" onClick={() => props.onResponder("rechazar")}>
          Rechazar (n)
        </Boton>
      </div>
    </div>
  );
}
