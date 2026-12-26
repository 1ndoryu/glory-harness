class RepositorioFacturas:
    def __init__(self):
        self._facturas = {}

    def existe(self, factura_id):
        return factura_id in self._facturas

    def guardar(self, factura):
        self._facturas[factura.id] = factura

    def obtener(self, factura_id):
        return self._facturas.get(factura_id)

    def listar(self):
        return [self._facturas[clave] for clave in sorted(self._facturas)]
