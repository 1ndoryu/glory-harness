class RepositorioProductos:
    def __init__(self, iniciales=None):
        self._datos = {}
        for producto in iniciales or []:
            self._datos[(producto.tenant, producto.id)] = producto

    def obtener(self, tenant, producto_id):
        return self._datos.get((tenant, producto_id))

    def guardar(self, producto):
        self._datos[(producto.tenant, producto.id)] = producto

    def eliminar(self, tenant, producto_id):
        return self._datos.pop((tenant, producto_id), None)
