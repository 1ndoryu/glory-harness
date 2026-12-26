class Repositorio:
    def __init__(self, items):
        self.items = sorted(items, key=lambda item: item['id'])

    def listar(self, pagina=1, tamano=10):
        inicio = (pagina - 1) * tamano
        return self.items[inicio:inicio + tamano]
