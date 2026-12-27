import unittest
from postales.validador import validar_codigo

class ValidadorTest(unittest.TestCase):
    def test_codigo_valido(self):
        self.assertEqual(validar_codigo("28001"), "28001")
