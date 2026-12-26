from .errores import ErrorCache


class GestorCache:
    def __init__(self, capacidad=3, ttl=60, reloj=None):
        # TODO: implementar segun docs/spec.md
        raise NotImplementedError('GestorCache pendiente')

    def guardar(self, clave, valor, ttl=None):
        raise NotImplementedError

    def obtener(self, clave, defecto=None):
        raise NotImplementedError

    def invalidar(self, clave):
        raise NotImplementedError

    def invalidar_prefijo(self, prefijo):
        raise NotImplementedError

    def metricas(self):
        raise NotImplementedError
