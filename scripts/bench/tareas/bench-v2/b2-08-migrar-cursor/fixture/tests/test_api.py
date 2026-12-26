import unittest

from paginacion.api import listar
from paginacion.repositorio import Repositorio
from paginacion.servicio import Servicio


class TestApi(unittest.TestCase):
    def test_listar(self):
        servicio = Servicio(Repositorio([{'id': '1', 'nombre': 'A'}]))
        self.assertEqual(listar(servicio, pagina=1, tamano=10)['items'][0]['id'], '1')


if __name__ == '__main__':
    unittest.main()
