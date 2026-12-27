from dataclasses import dataclass

@dataclass
class Suscripcion:
    id: str
    cliente: str
    vence: str
    estado: str = "activa"
