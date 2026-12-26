import json
import unittest

from paginacion.api import listar
from paginacion.errores import ErrorCursor
from paginacion.repositorio import Repositorio
from paginacion.servicio import Servicio


class TestCursorOculto(unittest.TestCase):
    def setUp(self):
        datos = [{'id': str(i), 'nombre': f'C{i}'} for i in (3, 1, 5, 2, 4)]
        self.servicio = Servicio(Repositorio(datos))

    def test_recorre_sin_duplicados(self):
        vistos = []
        cursor = None
        while True:
            pagina = self.servicio.listar(cursor=cursor, limite=2)
            vistos.extend(x['id'] for x in pagina['items'])
            cursor = pagina['siguiente']
            if cursor is None:
                break
        self.assertEqual(vistos, ['1', '2', '3', '4', '5'])

    def test_cursor_invalido(self):
        with self.assertRaises(ErrorCursor):
            self.servicio.listar(cursor='99', limite=2)

    def test_limite_invalido(self):
        for limite in (0, 101, '2', True):
            with self.assertRaises(ErrorCursor):
                self.servicio.listar(limite=limite)

    def test_api_json(self):
        datos = listar(self.servicio, cursor=None, limite=2)
        self.assertEqual([x['id'] for x in datos['items']], ['1', '2'])
        self.assertEqual(datos['siguiente'], '2')
        json.dumps(datos)


if __name__ == '__main__':
    unittest.main()
