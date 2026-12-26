import json
import unittest
from decimal import Decimal

from facturacion.api import crear_factura
from facturacion.descuentos import aplicar_descuento
from facturacion.factura import calcular_total
from facturacion.impuestos import calcular_iva
from facturacion.precios import precio_con_iva
from facturacion.reporte import resumen_factura


class TestDecimalOculto(unittest.TestCase):
    def test_total_decimal_y_redondeo(self):
        total = calcular_total([{'cantidad': 3, 'precio_unitario': '0.10'}], descuento='0', moneda='EUR')
        self.assertIsInstance(total, Decimal)
        self.assertEqual(total, Decimal('0.30'))

    def test_half_up_en_precio_con_iva(self):
        self.assertEqual(precio_con_iva('1.005', '0'), Decimal('1.01'))
        self.assertEqual(calcular_iva('1.005', '0'), Decimal('1.01'))

    def test_descuento_decimal(self):
        self.assertEqual(aplicar_descuento('100.00', '12.5'), Decimal('87.50'))

    def test_rechaza_float(self):
        with self.assertRaises(TypeError):
            calcular_total([{'cantidad': 1, 'precio_unitario': 1.0}], descuento='0', moneda='EUR')

    def test_moneda_invalida(self):
        with self.assertRaises(ValueError):
            calcular_total([], descuento='0', moneda='XYZ')

    def test_api_total_string(self):
        factura = crear_factura([{'cantidad': 3, 'precio_unitario': '0.10'}], descuento='0', moneda='EUR')
        self.assertEqual(factura['total'], '0.30')
        self.assertEqual(resumen_factura([{'cantidad': 3, 'precio_unitario': '0.10'}], descuento='0', moneda='EUR'), '0.30 EUR')


if __name__ == '__main__':
    unittest.main()
