from dataclasses import dataclass


@dataclass
class Producto:
    id: str
    tenant: str
    nombre: str
    precio: int
    version: int = 1

    def con_cambios(self, nombre=None, precio=None):
        return Producto(
            id=self.id,
            tenant=self.tenant,
            nombre=self.nombre if nombre is None else nombre,
            precio=self.precio if precio is None else precio,
            version=self.version + 1,
        )
