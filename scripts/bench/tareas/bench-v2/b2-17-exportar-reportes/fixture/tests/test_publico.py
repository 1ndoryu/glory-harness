import unittest

from publico.contrato import COLUMNAS, MONEDAS, VERSION


class PublicoTest(unittest.TestCase):
    def test_contrato(self):
        self.assertEqual(VERSION, '1.0')
        self.assertEqual(COLUMNAS, ('cliente', 'total_centavos', 'moneda'))
        self.assertEqual(MONEDAS, ('USD', 'EUR'))
