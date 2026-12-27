import unittest
from fechas.rango import parsear_rango

class OcultoRangoTest(unittest.TestCase):
    def test_incluye_extremos_y_bisiesto(self):
        self.assertEqual(parsear_rango("2024-02-28..2024-03-01"), ["2024-02-28", "2024-02-29", "2024-03-01"])
        self.assertEqual(parsear_rango("2024-02-29..2024-02-29"), ["2024-02-29"])

    def test_no_bisiesto(self):
        self.assertEqual(parsear_rango("2023-02-28..2023-03-01"), ["2023-02-28", "2023-03-01"])

    def test_invertido_y_formato(self):
        for texto in ("2024-03-02..2024-03-01", "2024-02-30..2024-03-01", "2024-03-01", "2024-03-01..2024-03-02..2024-03-03"):
            with self.assertRaises(ValueError):
                parsear_rango(texto)

    def test_formato_estricto(self):
        for texto in ("20240228..20240301", "2024-2-3..2024-2-4", "2024-W01-1..2024-W01-2", "2024-02-28 .. 2024-03-01", "2024-02-28..2024-03-01 "):
            with self.assertRaises(ValueError):
                parsear_rango(texto)

    def test_no_string(self):
        for texto in (None, 20240101, ["2024-01-01..2024-01-02"]):
            with self.assertRaises(ValueError):
                parsear_rango(texto)

    def test_rango_demasiado_largo(self):
        with self.assertRaises(ValueError):
            parsear_rango("2024-01-01..2025-01-02")

    def test_limite_366_dias(self):
        dias = parsear_rango("2024-01-01..2024-12-31")
        self.assertEqual(len(dias), 366)
        self.assertEqual(dias[0], "2024-01-01")
        self.assertEqual(dias[-1], "2024-12-31")
        with self.assertRaises(ValueError):
            parsear_rango("2024-01-01..2025-01-01")
