import unittest

from importador.csv_parser import parsear_csv


class TestParserBasico(unittest.TestCase):
    def test_dos_columnas(self):
        self.assertEqual(parsear_csv('a,b\n1,2\n'), [['a', 'b'], ['1', '2']])

    def test_una_columna(self):
        self.assertEqual(parsear_csv('a\nb\n'), [['a'], ['b']])


if __name__ == '__main__':
    unittest.main()
