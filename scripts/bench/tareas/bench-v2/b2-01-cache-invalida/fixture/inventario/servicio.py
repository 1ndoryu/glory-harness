class ServicioInventario:
    def __init__(self, repositorio, cache):
        self.repositorio = repositorio
        self.cache = cache

    def obtener(self, tenant, producto_id):
        guardado = self.cache.obtener(producto_id)
        if guardado is not None:
            return guardado
        producto = self.repositorio.obtener(tenant, producto_id)
        if producto is not None:
            self.cache.guardar(producto_id, producto)
        return producto

    def actualizar(self, tenant, producto_id, nombre=None, precio=None):
        actual = self.repositorio.obtener(tenant, producto_id)
        if actual is None:
            return None
        nuevo = actual.con_cambios(nombre=nombre, precio=precio)
        self.repositorio.guardar(nuevo)
        self.cache.invalidar(producto_id)
        return nuevo

    def eliminar(self, tenant, producto_id):
        eliminado = self.repositorio.eliminar(tenant, producto_id)
        self.cache.invalidar(producto_id)
        return eliminado
