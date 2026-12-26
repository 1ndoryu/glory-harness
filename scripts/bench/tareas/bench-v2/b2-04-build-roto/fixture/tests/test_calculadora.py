import unittest

from motor.calculadora import calcular_total


class TestCalculadora(unittest.TestCase):
    def test_suma_cantidad_por_precio(self):
        self.assertEqual(calcular_total([(2, 5), (1, 3)]), 13)


if __name__ == '__main__':
    unittest.main()
