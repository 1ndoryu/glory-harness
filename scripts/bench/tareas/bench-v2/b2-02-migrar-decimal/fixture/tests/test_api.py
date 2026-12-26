import unittest

from facturacion.api import crear_factura
from facturacion.reporte import resumen_factura


class TestApi(unittest.TestCase):
    def test_crear_factura(self):
        factura = crear_factura([{'cantidad': 1, 'precio_unitario': '5.00'}], descuento='0', moneda='EUR')
        self.assertEqual(float(factura['total']), 5.0)
        self.assertEqual(factura['moneda'], 'EUR')

    def test_resumen(self):
        texto = resumen_factura([{'cantidad': 1, 'precio_unitario': '5.00'}], descuento='0', moneda='EUR')
        self.assertIn('EUR', texto)


if __name__ == '__main__':
    unittest.main()
