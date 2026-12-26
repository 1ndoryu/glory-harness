import unittest

from paginacion.repositorio import Repositorio
from paginacion.servicio import Servicio


class TestServicio(unittest.TestCase):
    def setUp(self):
        self.servicio = Servicio(Repositorio([
            {'id': '2', 'nombre': 'B'},
            {'id': '1', 'nombre': 'A'},
            {'id': '3', 'nombre': 'C'},
        ]))

    def test_pagina_uno(self):
        datos = self.servicio.listar(pagina=1, tamano=2)
        self.assertEqual([x['id'] for x in datos['items']], ['1', '2'])
        self.assertEqual(datos['pagina'], 1)


if __name__ == '__main__':
    unittest.main()
