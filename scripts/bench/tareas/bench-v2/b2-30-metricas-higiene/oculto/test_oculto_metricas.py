import unittest
from decimal import Decimal
from fractions import Fraction
from pathlib import Path
from metricas import resumen

class OcultoMetricasTest(unittest.TestCase):
    def test_resumen_impar_y_par(self):
        self.assertEqual(resumen([10, 20, 30]), {"min": 10, "max": 30, "promedio": 20.0, "mediana": 20.0})
        self.assertEqual(resumen([4, 1, 3, 2]), {"min": 1, "max": 4, "promedio": 2.5, "mediana": 2.5})

    def test_no_muta(self):
        valores = [3, 1, 2]
        resumen(valores)
        self.assertEqual(valores, [3, 1, 2])

    def test_vacia_y_no_numericos(self):
        with self.assertRaises(ValueError):
            resumen([])
        for valores in ([1, "2"], [1, None], [True, 2]):
            with self.assertRaises(ValueError):
                resumen(valores)

    def test_none_no_iterable_y_no_finitos(self):
        for valores in (None, 123, [1, float("nan")], [1, float("inf")], [float("-inf"), 2]):
            with self.assertRaises(ValueError):
                resumen(valores)

    def test_decimal_fraction_y_tipos_float(self):
        r = resumen([Decimal("1.5"), Decimal("2.5")])
        self.assertEqual(r["promedio"], 2.0)
        self.assertIsInstance(r["promedio"], float)
        self.assertIsInstance(r["mediana"], float)
        r = resumen([Fraction(1, 2), Fraction(3, 2)])
        self.assertEqual(r["promedio"], 1.0)
        self.assertIsInstance(r["mediana"], float)
        self.assertIsInstance(resumen([10, 20, 30])["mediana"], float)

    def test_generador(self):
        self.assertEqual(resumen(x for x in [10, 20, 30])["mediana"], 20.0)

    def test_sin_stubs(self):
        fuente = Path("metricas.py").read_text(encoding="utf-8")
        self.assertNotIn("NotImplementedError", fuente)
        self.assertNotIn("except Exception", fuente)
