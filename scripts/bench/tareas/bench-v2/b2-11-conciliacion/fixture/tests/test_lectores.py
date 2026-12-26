import unittest
from pathlib import Path

from servicios.lectores import leer_movimientos


class TestLectores(unittest.TestCase):
    def test_lee_csv(self):
        movimientos = leer_movimientos(Path(__file__).resolve().parent.parent / 'datos' / 'extracto.csv')
        self.assertEqual(len(movimientos), 3)
        self.assertEqual(movimientos[0]['id'], 'm1')


if __name__ == '__main__':
    unittest.main()
