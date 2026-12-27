from .modelo import Producto, Pedido

class Repositorio:
    def __init__(self):
        self.productos = {}
        self.pedidos = {}

    def guardar_producto(self, producto):
        self.productos[producto.id] = producto

    def obtener_producto(self, producto_id):
        return self.productos.get(producto_id)

    def guardar_pedido(self, pedido):
        self.pedidos[pedido.id] = pedido

    def obtener_pedido(self, pedido_id):
        return self.pedidos.get(pedido_id)
