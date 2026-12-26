import sys

from .api import listar
from .repositorio import Repositorio
from .servicio import Servicio


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    datos = [{'id': str(i), 'nombre': f'Cliente {i}'} for i in range(1, 6)]
    servicio = Servicio(Repositorio(datos))
    pagina = int(argv[0]) if argv else 1
    print(listar(servicio, pagina=pagina, tamano=2))
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
