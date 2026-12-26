import unittest

from plantillas.reporte import saludar


class TestReporte(unittest.TestCase):
    def test_saludar(self):
        self.assertEqual(saludar('Luis'), 'Hola Luis')


if __name__ == '__main__':
    unittest.main()
