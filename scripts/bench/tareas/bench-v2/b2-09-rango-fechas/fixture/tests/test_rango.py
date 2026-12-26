import unittest
from datetime import date

from calendario.rango import parsear_rango


class TestRango(unittest.TestCase):
    def test_dia_suelto(self):
        self.assertEqual(parsear_rango('2026-01-15'), (date(2026, 1, 15), date(2026, 1, 15)))

    def test_dos_fechas(self):
        self.assertEqual(
            parsear_rango('2026-01-01..2026-01-31'),
            (date(2026, 1, 1), date(2026, 1, 31)),
        )


if __name__ == '__main__':
    unittest.main()
