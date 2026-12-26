import unittest

from descuentos.calculadora import aplicar_cupon, calcular_descuento
from descuentos.cupones import Cupon


class CuponesTest(unittest.TestCase):
    def test_porcentaje_simple(self):
        resultado = calcular_descuento(1000, [Cupon('porcentaje', 10, 'P10')])
        self.assertEqual(resultado['descuento'], 100)
        self.assertEqual(resultado['total'], 900)

    def test_fijo_y_porcentaje(self):
        resultado = aplicar_cupon(1000, Cupon('fijo', 200, 'F200'))
        self.assertEqual(resultado['total'], 800)
