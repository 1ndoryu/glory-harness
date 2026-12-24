import unittest

from calculadora import multiplicar, sumar


class PruebasCalculadora(unittest.TestCase):
    def test_sumar(self):
        self.assertEqual(sumar(2, 3), 5)

    def test_multiplicar(self):
        self.assertEqual(multiplicar(4, 3), 12)


if __name__ == "__main__":
    unittest.main()
