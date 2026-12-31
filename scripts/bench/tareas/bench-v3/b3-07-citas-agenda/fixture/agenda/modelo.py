from dataclasses import dataclass


@dataclass(frozen=True)
class Cita:
    fecha: str
    inicio: int
    fin: int
    sala: str
    titulo: str
