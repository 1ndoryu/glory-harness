import unittest

from servicio.validacion import validar_ventas


class TestValidacion(unittest.TestCase):
    def test_dos_ventas(self):
        self.assertTrue(validar_ventas([
            {'producto': 'A', 'cantidad': 1, 'precio': 2},
            {'producto': 'B', 'cantidad': 2, 'precio': 3},
        ]))


if __name__ == '__main__':
    unittest.main()
