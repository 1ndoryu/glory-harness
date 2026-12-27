import unittest

from descuentos.calculadora import aplicar_cupon, calcular_descuento
from descuentos.cupones import Cupon, validar_cupon
from descuentos.errores import ErrorDescuento


class OcultoDescuentosTest(unittest.TestCase):
    def test_validar_cupon(self):
        self.assertEqual(validar_cupon(Cupon('porcentaje', 0, 'P0')).codigo, 'P0')
        self.assertEqual(validar_cupon(Cupon('fijo', 0, 'F0')).codigo, 'F0')
        self.assertEqual(validar_cupon(Cupon('fijo', 10, ' f ')).codigo, 'F')
        for cupon in (
            Cupon('otro', 10, 'X'),
            Cupon('porcentaje', 101, 'P'),
            Cupon('porcentaje', -1, 'P'),
            Cupon('fijo', -1, 'F'),
            Cupon('fijo', True, 'F'),
            Cupon('fijo', 10, '   '),
        ):
            with self.assertRaises(ErrorDescuento):
                validar_cupon(cupon)

    def test_subtotal_invalido(self):
        for subtotal in (-1, True, '100', 1.5):
            with self.assertRaises(ErrorDescuento):
                calcular_descuento(subtotal, [])

    def test_limites_y_duplicados(self):
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('fijo', 10, 'A'), Cupon('fijo', 20, 'B')])
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('porcentaje', 10, 'A'), Cupon('porcentaje', 20, 'B')])
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('fijo', 10, 'A'), Cupon('porcentaje', 10, 'A')])
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('fijo', 10, ' a '), Cupon('porcentaje', 10, 'A')])
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('fijo', 10, 'A'), Cupon('porcentaje', 10, 'B'), Cupon('fijo', 5, 'C')])

    def test_orden_y_redondeo_half_up(self):
        resultado = calcular_descuento(999, [Cupon('porcentaje', 15, 'P15')])
        self.assertEqual(resultado['descuento'], 150)
        self.assertEqual(resultado['total'], 849)
        resultado = calcular_descuento(1000, [Cupon('porcentaje', 10, 'P10'), Cupon('fijo', 300, 'F300')])
        self.assertEqual(resultado['descuento'], 370)
        self.assertEqual(resultado['total'], 630)
        self.assertEqual(resultado['cupones'], ['F300', 'P10'])

    def test_generador_y_codigos_case_insensitive(self):
        cupones = (c for c in [Cupon('fijo', 100, ' f '), Cupon('porcentaje', 10, ' p ')])
        resultado = calcular_descuento(1000, cupones)
        self.assertEqual(resultado['cupones'], ['F', 'P'])
        self.assertEqual(resultado['descuento'], 190)
        self.assertEqual(resultado['total'], 810)
        with self.assertRaises(ErrorDescuento):
            calcular_descuento(1000, [Cupon('fijo', 100, 'a'), Cupon('porcentaje', 10, 'A')])

    def test_fijo_mayor_que_subtotal(self):
        resultado = aplicar_cupon(500, Cupon('fijo', 900, 'F900'))
        self.assertEqual(resultado['descuento'], 500)
        self.assertEqual(resultado['total'], 0)

    def test_cero_y_cien(self):
        self.assertEqual(calcular_descuento(1234, [])['descuento'], 0)
        self.assertEqual(calcular_descuento(1234, [Cupon('porcentaje', 100, 'P100')])['total'], 0)
        self.assertEqual(calcular_descuento(1234, [Cupon('porcentaje', 0, 'P0')])['descuento'], 0)
