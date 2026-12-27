import unittest
from pathlib import Path
from pedidos import aplicar_descuento, calcular_total

class OcultoPedidosTest(unittest.TestCase):
    def test_total(self):
        self.assertEqual(calcular_total([{"precio": 100, "cantidad": 2}, {"precio": 50, "cantidad": 3}]), 350)
        self.assertEqual(calcular_total([]), 0)

    def test_validaciones(self):
        for items in ([{"precio": -1, "cantidad": 1}], [{"precio": 10, "cantidad": 0}], [{"precio": 10.5, "cantidad": 1}]):
            with self.assertRaises(ValueError):
                calcular_total(items)

    def test_descuento(self):
        self.assertEqual(aplicar_descuento(1000, 15), 850)
        self.assertEqual(aplicar_descuento(999, 10), 899)
        self.assertEqual(aplicar_descuento(1000, 0), 1000)
        self.assertEqual(aplicar_descuento(1000, 100), 0)
        for porcentaje in (-1, 101, "10"):
            with self.assertRaises(ValueError):
                aplicar_descuento(1000, porcentaje)

    def test_sin_stubs(self):
        fuente = Path("pedidos.py").read_text(encoding="utf-8")
        self.assertNotIn("NotImplementedError", fuente)
        self.assertNotIn("except Exception", fuente)
