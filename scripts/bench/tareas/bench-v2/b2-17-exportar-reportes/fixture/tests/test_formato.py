import unittest

from reportes.formato import formatear_fila, formatear_monto


class FormatoTest(unittest.TestCase):
    def test_formatea_montos(self):
        self.assertEqual(formatear_monto(1500, 'USD'), 'USD 15.00')
        self.assertEqual(formatear_monto(5, 'EUR'), 'EUR 0.05')
        self.assertEqual(formatear_fila('acme', 1500, 'USD'), 'acme|USD 15.00')
