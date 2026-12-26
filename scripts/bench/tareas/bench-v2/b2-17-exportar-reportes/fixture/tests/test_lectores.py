import unittest
from pathlib import Path

from reportes.lectores import leer_clientes, leer_ventas

RAIZ = Path(__file__).resolve().parent.parent


class LectoresTest(unittest.TestCase):
    def test_lee_ventas_y_clientes(self):
        ventas = leer_ventas(RAIZ / 'datos' / 'ventas.csv')
        clientes = leer_clientes(RAIZ / 'datos' / 'clientes.json')
        self.assertEqual(len(ventas), 5)
        self.assertEqual(ventas[0]['importe_centavos'], 1000)
        self.assertTrue(clientes['acme']['activo'])
