import unittest
from contrato import Pedido
from exportador import exportar_csv

class ExportadorTest(unittest.TestCase):
    def test_vacio(self):
        self.assertEqual(exportar_csv([]), "id,cliente,total\n")
