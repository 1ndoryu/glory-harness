import unittest

from ordenar import mayores


class PruebasOrdenar(unittest.TestCase):
    def test_mayores(self):
        self.assertEqual(mayores([1, 5, 2, 8], 3), [5, 8])

    def test_vacio(self):
        self.assertEqual(mayores([], 1), [])

    def test_ninguno_pasa(self):
        self.assertEqual(mayores([1, 2], 10), [])


if __name__ == "__main__":
    unittest.main()
