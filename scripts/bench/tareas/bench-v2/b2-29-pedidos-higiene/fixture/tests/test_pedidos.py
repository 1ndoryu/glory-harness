import unittest
from pedidos import calcular_total

class PedidosTest(unittest.TestCase):
    def test_vacio(self):
        self.assertEqual(calcular_total([]), 0)
