VERSION = '2.4'


def crear_cliente(nombre):
    if not nombre or not nombre.strip():
        raise ValueError('nombre de cliente vacio')
    return {'nombre': nombre.strip(), 'version': VERSION}
