import unittest
from inventario.repositorio import Repositorio
from inventario.servicio import ServicioInventario

class ServicioInventarioTest(unittest.TestCase):
    def test_confirmar_descuenta_stock(self):
        repo = Repositorio()
        servicio = ServicioInventario(repo)
        servicio.crear_producto("p1", 10)
        servicio.crear_pedido("o1", "p1", 3)
        pedido = servicio.confirmar("o1")
        self.assertEqual(pedido.estado, "confirmado")
        self.assertEqual(repo.obtener_producto("p1").stock, 7)
