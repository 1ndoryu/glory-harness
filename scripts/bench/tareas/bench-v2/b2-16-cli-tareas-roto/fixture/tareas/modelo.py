from dataclasses import dataclass


@dataclass
class Tarea:
    id: str
    titulo: str
    prioridad: str = 'media'
    completada: bool = False
