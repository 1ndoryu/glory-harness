import unittest
from reportes import generar_reporte

class ReportesTest(unittest.TestCase):
    def test_vacio(self):
        self.assertEqual(generar_reporte([]), [])
