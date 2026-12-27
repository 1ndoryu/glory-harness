from dataclasses import dataclass

@dataclass
class Producto:
    id: str
    stock: int

@dataclass
class Pedido:
    id: str
    producto_id: str
    cantidad: int
    estado: str = "pendiente"
