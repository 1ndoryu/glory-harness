import csv
import json
from pathlib import Path

from .errores import ErrorExportacion


def leer_ventas(ruta):
    filas = []
    with Path(ruta).open(encoding='utf-8', newline='') as archivo:
        for fila in csv.DictReader(archivo):
            try:
                importe = int(fila['importe_centavos'])
            except (KeyError, TypeError, ValueError) as exc:
                raise ErrorExportacion(f'venta invalida: {fila}') from exc
            cliente = (fila.get('cliente') or '').strip()
            moneda = (fila.get('moneda') or '').strip()
            if not cliente or not moneda:
                raise ErrorExportacion(f'venta invalida: {fila}')
            filas.append({'cliente': cliente, 'importe_centavos': importe, 'moneda': moneda})
    return filas


def leer_clientes(ruta):
    datos = json.loads(Path(ruta).read_text(encoding='utf-8'))
    if not isinstance(datos, dict):
        raise ErrorExportacion('clientes invalidos')
    return datos
