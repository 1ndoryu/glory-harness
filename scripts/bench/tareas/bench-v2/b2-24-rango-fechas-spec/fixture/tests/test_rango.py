import unittest
from fechas.rango import parsear_rango

class RangoTest(unittest.TestCase):
    def test_rango_simple(self):
        self.assertEqual(parsear_rango("2024-03-01..2024-03-02"), ["2024-03-01", "2024-03-02"])
