import unittest
from contrato import Pedido
from exportador import exportar_csv

class OcultoExportadorTest(unittest.TestCase):
    def test_orden_y_escape(self):
        pedidos = [
            Pedido("p2", "Acme, SA", 20),
            Pedido("p1", 'Juan "JJ"', 10),
        ]
        original = list(pedidos)
        csv = exportar_csv(pedidos)
        self.assertEqual(pedidos, original)
        self.assertEqual(csv, 'id,cliente,total\np1,"Juan ""JJ""",10\np2,"Acme, SA",20\n')

    def test_vacio(self):
        self.assertEqual(exportar_csv([]), "id,cliente,total\n")

    def test_generador_y_tupla(self):
        pedidos = (Pedido("p2", "B", 2), Pedido("p1", "A", 1))
        self.assertEqual(exportar_csv(pedidos), "id,cliente,total\np1,A,1\np2,B,2\n")
        generador = (Pedido("p1", "A", 1) for _ in range(1))
        self.assertEqual(exportar_csv(generador), "id,cliente,total\np1,A,1\n")

    def test_saltos_de_linea_internos(self):
        pedidos = [
            Pedido("p1", "Linea1\nLinea2", 10),
            Pedido("p2", "A\rB", 20),
        ]
        self.assertEqual(exportar_csv(pedidos), 'id,cliente,total\np1,"Linea1\nLinea2",10\np2,"A\rB",20\n')

    def test_campos_vacios_y_espacios(self):
        pedidos = [Pedido("p1", "", 0), Pedido("p2", " A ", 1)]
        self.assertEqual(exportar_csv(pedidos), "id,cliente,total\np1,,0\np2, A ,1\n")

    def test_pedidos_invalidos(self):
        for pedidos in (None, [object()], [{"id": "p1", "cliente": "x", "total": 1}]):
            with self.assertRaises(TypeError):
                exportar_csv(pedidos)

    def test_contrato_congelado(self):
        pedido = Pedido("p1", "x", 1)
        self.assertEqual((pedido.id, pedido.cliente, pedido.total), ("p1", "x", 1))
