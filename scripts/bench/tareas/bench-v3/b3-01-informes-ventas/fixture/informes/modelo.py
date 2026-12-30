from dataclasses import dataclass


@dataclass(frozen=True)
class Venta:
    region: str
    region_original: str
    producto: str
    unidades: int
    precio_centavos: int
