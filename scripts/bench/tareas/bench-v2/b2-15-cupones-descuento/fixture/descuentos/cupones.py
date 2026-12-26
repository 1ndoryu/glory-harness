from dataclasses import dataclass


@dataclass(frozen=True)
class Cupon:
    tipo: str
    valor: int
    codigo: str
