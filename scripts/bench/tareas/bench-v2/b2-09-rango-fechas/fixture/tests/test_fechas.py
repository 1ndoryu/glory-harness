import unittest
from datetime import date

from calendario.fechas import parsear_fecha


class TestFechas(unittest.TestCase):
    def test_fecha_simple(self):
        self.assertEqual(parsear_fecha('2026-01-15'), date(2026, 1, 15))


if __name__ == '__main__':
    unittest.main()
