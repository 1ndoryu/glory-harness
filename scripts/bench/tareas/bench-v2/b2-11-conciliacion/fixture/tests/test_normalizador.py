import unittest

from servicios.normalizador import normalizar_monto


class TestNormalizador(unittest.TestCase):
    def test_centavos(self):
        self.assertEqual(normalizar_monto('10.00'), 1000)
        self.assertEqual(normalizar_monto(10.005), 1001)


if __name__ == '__main__':
    unittest.main()
