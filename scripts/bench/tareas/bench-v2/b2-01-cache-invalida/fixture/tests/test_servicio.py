import unittest

from inventario.cache import CacheMemoria
from inventario.modelo import Producto
from inventario.repositorio import RepositorioProductos
from inventario.servicio import ServicioInventario


class TestServicio(unittest.TestCase):
    def setUp(self):
        self.repo = RepositorioProductos([Producto('p1', 'acme', 'Cafe', 10)])
        self.cache = CacheMemoria()
        self.servicio = ServicioInventario(self.repo, self.cache)

    def test_obtener_y_actualizar_mismo_tenant(self):
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 10)
        nuevo = self.servicio.actualizar('acme', 'p1', precio=15)
        self.assertEqual(nuevo.precio, 15)
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 15)

    def test_eliminar(self):
        self.assertIsNotNone(self.servicio.eliminar('acme', 'p1'))
        self.assertIsNone(self.servicio.obtener('acme', 'p1'))


if __name__ == '__main__':
    unittest.main()
