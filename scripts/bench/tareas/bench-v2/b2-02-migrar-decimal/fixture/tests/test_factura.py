import unittest

from facturacion.factura import calcular_total


class TestFactura(unittest.TestCase):
    def test_total_basico(self):
        total = calcular_total(
            [{'cantidad': 2, 'precio_unitario': '5.00'}],
            descuento='10', moneda='EUR',
        )
        self.assertEqual(float(total), 9.0)

    def test_varias_lineas(self):
        total = calcular_total([
            {'cantidad': 1, 'precio_unitario': '10.00'},
            {'cantidad': 3, 'precio_unitario': '2.50'},
        ], descuento='0', moneda='USD')
        self.assertEqual(float(total), 17.5)


if __name__ == '__main__':
    unittest.main()
