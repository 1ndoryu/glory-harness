import unittest

from servicio.validacion import validar_ventas


class TestValidacionBasica(unittest.TestCase):
    def test_venta_minima(self):
        self.assertTrue(validar_ventas([{'producto': 'A', 'cantidad': 1, 'precio': 2}]))


if __name__ == '__main__':
    unittest.main()
