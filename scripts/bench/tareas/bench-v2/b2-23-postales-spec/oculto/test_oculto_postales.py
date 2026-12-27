import unittest
from postales.validador import validar_codigo

class OcultoPostalesTest(unittest.TestCase):
    def test_validos(self):
        self.assertEqual(validar_codigo("28001"), "28001")
        self.assertEqual(validar_codigo(" 08001 "), "08001")
        self.assertEqual(validar_codigo("52001"), "52001")
        self.assertEqual(validar_codigo("01000"), "01000")
        self.assertEqual(validar_codigo("52000"), "52000")
        self.assertEqual(validar_codigo("\t28001\n"), "28001")

    def test_invalidos(self):
        for codigo in ("2800", "280011", "28A01", "00280", "53001", "00001", "53000", "", "  ", None, 28001, True):
            with self.assertRaises(ValueError):
                validar_codigo(codigo)

    def test_digitos_ascii(self):
        for codigo in ("２８００１", "٢٨٠٠١", "2800１"):
            with self.assertRaises(ValueError):
                validar_codigo(codigo)
