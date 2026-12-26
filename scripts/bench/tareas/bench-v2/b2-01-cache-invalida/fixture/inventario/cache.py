class CacheMemoria:
    def __init__(self):
        self._datos = {}

    def clave(self, producto_id):
        return producto_id

    def obtener(self, producto_id):
        return self._datos.get(self.clave(producto_id))

    def guardar(self, producto_id, producto):
        self._datos[self.clave(producto_id)] = producto

    def invalidar(self, producto_id):
        self._datos.pop(self.clave(producto_id), None)
