from dataclasses import dataclass


@dataclass(frozen=True)
class Movimiento:
    fecha: str
    tipo: str
    tipo_original: str
    importe_centavos: int
    concepto: str
