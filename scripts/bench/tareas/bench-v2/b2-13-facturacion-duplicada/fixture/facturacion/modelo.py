from dataclasses import dataclass


@dataclass(frozen=True)
class Factura:
    id: str
    cliente: str
    monto_centavos: int
    estado: str = 'pendiente'

    def con_estado(self, estado):
        return Factura(self.id, self.cliente, self.monto_centavos, estado)
