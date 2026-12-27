import unittest

from inventario.api import consultar_producto
from inventario.cache import CacheMemoria
from inventario.modelo import Producto
from inventario.repositorio import RepositorioProductos
from inventario.servicio import ServicioInventario


class TestCacheOculto(unittest.TestCase):
    def setUp(self):
        self.repo = RepositorioProductos([
            Producto('p1', 'acme', 'Cafe acme', 10),
            Producto('p1', 'globex', 'Cafe globex', 20),
        ])
        self.cache = CacheMemoria()
        self.servicio = ServicioInventario(self.repo, self.cache)

    def test_aisla_tenants_con_mismo_id(self):
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 10)
        self.assertEqual(self.servicio.obtener('globex', 'p1').precio, 20)
        self.assertEqual(consultar_producto(self.servicio, 'globex', 'p1')['precio'], 20)

    def test_actualizar_invalida_solo_su_tenant(self):
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 10)
        self.assertEqual(self.servicio.obtener('globex', 'p1').precio, 20)
        self.servicio.actualizar('acme', 'p1', precio=15)
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 15)
        self.assertEqual(self.servicio.obtener('globex', 'p1').precio, 20)

    def test_eliminar_invalida_su_tenant(self):
        self.servicio.obtener('acme', 'p1')
        self.servicio.eliminar('acme', 'p1')
        self.assertIsNone(self.servicio.obtener('acme', 'p1'))
        self.assertEqual(self.servicio.obtener('globex', 'p1').precio, 20)

    def test_cache_no_colisiona_con_separadores(self):
        repo = RepositorioProductos([
            Producto('c', 'a:b', 'Uno', 1),
            Producto('b:c', 'a', 'Dos', 2),
        ])
        servicio = ServicioInventario(repo, CacheMemoria())
        self.assertEqual(servicio.obtener('a:b', 'c').precio, 1)
        self.assertEqual(servicio.obtener('a', 'b:c').precio, 2)

    def test_no_cachea_ausencias(self):
        self.assertIsNone(self.servicio.obtener('acme', 'nuevo'))
        self.repo.guardar(Producto('nuevo', 'acme', 'Nuevo', 7))
        self.assertEqual(self.servicio.obtener('acme', 'nuevo').precio, 7)

    def test_actualizar_precio_cero_y_version(self):
        actualizado = self.servicio.actualizar('acme', 'p1', precio=0)
        self.assertEqual(actualizado.precio, 0)
        self.assertEqual(actualizado.version, 2)
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 0)
        self.assertEqual(self.servicio.obtener('globex', 'p1').precio, 20)

    def test_actualizar_inexistente_no_toca_cache(self):
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 10)
        self.assertIsNone(self.servicio.actualizar('acme', 'nope', precio=99))
        self.assertEqual(self.servicio.obtener('acme', 'p1').precio, 10)


if __name__ == '__main__':
    unittest.main()
