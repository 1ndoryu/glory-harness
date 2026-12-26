import unittest

from importador.validador import validar_filas


class TestValidador(unittest.TestCase):
    def test_filas_validas(self):
        filas = [['a', 'b'], ['1', '2']]
        self.assertEqual(validar_filas(filas, 2), filas)


if __name__ == '__main__':
    unittest.main()
