import unittest
from metricas import resumen

class MetricasTest(unittest.TestCase):
    def test_basico(self):
        self.assertEqual(resumen([10, 20, 30])["promedio"], 20.0)
