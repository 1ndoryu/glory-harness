from .errores import ErrorPlantilla
from .filtros import FILTROS
from .parser import parsear


def render(plantilla, datos):
    salida = []
    for token in parsear(plantilla):
        if token[0] == 'texto':
            salida.append(token[1])
            continue
        nombre = token[1]
        if nombre not in datos:
            raise ErrorPlantilla(f'variable desconocida: {nombre}')
        salida.append(str(datos[nombre]))
    return ''.join(salida)
