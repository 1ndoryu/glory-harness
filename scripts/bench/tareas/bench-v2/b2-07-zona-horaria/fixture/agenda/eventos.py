from dataclasses import dataclass
from datetime import datetime

from .convertidor import a_utc
from .zonas import offset_de


@dataclass
class Evento:
    id: str
    titulo: str
    inicio_utc: datetime
    duracion_min: int = 30


def crear_evento(id, titulo, inicio_local, zona='utc', duracion_min=30):
    return Evento(id, titulo, a_utc(inicio_local, offset_de(zona)), duracion_min)
