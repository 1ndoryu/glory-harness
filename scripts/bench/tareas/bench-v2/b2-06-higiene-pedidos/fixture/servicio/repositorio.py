class RepositorioPedidos:
    def __init__(self):
        self.guardados = []

    def guardar(self, pedido):
        self.guardados.append(pedido)
