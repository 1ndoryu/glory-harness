from .modelo import Pedido, Producto

class ServicioInventario:
    def __init__(self, repositorio):
        self.repositorio = repositorio

    def crear_producto(self, producto_id, stock):
        producto = Producto(producto_id, stock)
        self.repositorio.guardar_producto(producto)
        return producto

    def crear_pedido(self, pedido_id, producto_id, cantidad):
        pedido = Pedido(pedido_id, producto_id, cantidad)
        self.repositorio.guardar_pedido(pedido)
        return pedido

    def confirmar(self, pedido_id):
        pedido = self.repositorio.obtener_pedido(pedido_id)
        if pedido is None:
            raise KeyError(pedido_id)
        producto = self.repositorio.obtener_producto(pedido.producto_id)
        producto.stock -= pedido.cantidad
        self.repositorio.guardar_producto(producto)
        pedido.estado = "confirmado"
        self.repositorio.guardar_pedido(pedido)
        return pedido
