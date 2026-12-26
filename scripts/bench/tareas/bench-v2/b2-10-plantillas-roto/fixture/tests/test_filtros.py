import unittest

from plantillas.filtros import minusculas, mayusculas


class TestFiltros(unittest.TestCase):
    def test_mayusculas_y_minusculas(self):
        self.assertEqual(mayusculas('ana'), 'ANA')
        self.assertEqual(minusculas('ANA'), 'ana')


if __name__ == '__main__':
    unittest.main()
