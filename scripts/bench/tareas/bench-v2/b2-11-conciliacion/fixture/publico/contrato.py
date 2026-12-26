VERSION = '1.7'


def crear_reporte(titulo, filas):
    if not titulo or not titulo.strip():
        raise ValueError('titulo vacio')
    return {'titulo': titulo.strip(), 'filas': list(filas), 'version': VERSION}
