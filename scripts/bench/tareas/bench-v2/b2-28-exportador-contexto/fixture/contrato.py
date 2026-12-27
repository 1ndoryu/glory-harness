from dataclasses import dataclass

@dataclass(frozen=True)
class Pedido:
    id: str
    cliente: str
    total: int
