import unittest

from inventario.api import actualizar_producto, consultar_producto
from inventario.cache import CacheMemoria
from inventario.modelo import Producto
from inventario.repositorio import RepositorioProductos
from inventario.servicio import ServicioInventario


class TestApi(unittest.TestCase):
    def setUp(self):
        repo = RepositorioProductos([Producto('p1', 'acme', 'Cafe', 10)])
        self.servicio = ServicioInventario(repo, CacheMemoria())

    def test_consultar(self):
        datos = consultar_producto(self.servicio, 'acme', 'p1')
        self.assertTrue(datos['encontrado'])
        self.assertEqual(datos['precio'], 10)

    def test_actualizar(self):
        datos = actualizar_producto(self.servicio, 'acme', 'p1', precio=12)
        self.assertEqual(datos['precio'], 12)
        self.assertEqual(datos['version'], 2)


if __name__ == '__main__':
    unittest.main()
