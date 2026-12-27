import unittest
from inventario.repositorio import Repositorio
from inventario.servicio import ServicioInventario

class OcultoInventarioTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repositorio()
        self.servicio = ServicioInventario(self.repo)
        self.servicio.crear_producto("p1", 10)

    def test_confirmar_dos_veces_no_descuenta_dos_veces(self):
        self.servicio.crear_pedido("o1", "p1", 4)
        self.servicio.confirmar("o1")
        self.servicio.confirmar("o1")
        self.assertEqual(self.repo.obtener_producto("p1").stock, 6)

    def test_stock_insuficiente_no_modifica(self):
        self.servicio.crear_pedido("o1", "p1", 11)
        with self.assertRaises(ValueError):
            self.servicio.confirmar("o1")
        self.assertEqual(self.repo.obtener_producto("p1").stock, 10)
        self.assertEqual(self.repo.obtener_pedido("o1").estado, "pendiente")

    def test_pedido_inexistente(self):
        with self.assertRaises(KeyError):
            self.servicio.confirmar("nope")

    def test_cantidad_invalida(self):
        with self.assertRaises(ValueError):
            self.servicio.crear_pedido("o1", "p1", 0)
