from .repositorio import Repositorio


class Servicio:
    def __init__(self, repositorio):
        self.repositorio = repositorio

    def listar(self, pagina=1, tamano=10):
        return {
            'items': self.repositorio.listar(pagina, tamano),
            'pagina': pagina,
            'tamano': tamano,
        }
