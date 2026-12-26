import csv
from pathlib import Path


def leer_movimientos(ruta):
    with Path(ruta).open(encoding='utf-8', newline='') as archivo:
        return [
            {'id': fila['id'], 'monto': fila['monto'], 'fecha': fila['fecha']}
            for fila in csv.DictReader(archivo)
        ]
