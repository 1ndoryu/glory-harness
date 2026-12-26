import unittest

from motor import config
from motor.calculadora import calcular_total
from motor.errores import ErrorFormato
from motor.parser import parsear_linea
from motor.reporte import formatear
from motor.servicio import procesar


class TestMotorOculto(unittest.TestCase):
    def test_parsear_valor_con_igual(self):
        self.assertEqual(parsear_linea('token=a=b'), ('token', 'a=b'))

    def test_parsear_sin_igual(self):
        with self.assertRaises(ErrorFormato):
            parsear_linea('sin_igual')

    def test_calcular_total(self):
        self.assertEqual(calcular_total([(2, 5), (1, 3)]), 13)

    def test_limite(self):
        self.assertEqual(config.LIMITE, 100)
        self.assertEqual(procesar(['1=1'] * 100), 100)
        with self.assertRaises(ErrorFormato):
            procesar(['1=1'] * 101)

    def test_linea_invalida(self):
        with self.assertRaises(ErrorFormato):
            procesar(['2=x'])

    def test_reporte(self):
        self.assertEqual(formatear(13), 'Total: 13.00')


if __name__ == '__main__':
    unittest.main()
