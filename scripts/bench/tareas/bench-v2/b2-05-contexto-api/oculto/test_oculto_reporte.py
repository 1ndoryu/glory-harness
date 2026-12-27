import json
import unittest

from servicios.reportes import exportar_reporte


class TestReporteOculto(unittest.TestCase):
    def setUp(self):
        self.ventas = [
            {'producto': 'b', 'cantidad': 2},
            {'producto': 'a', 'cantidad': 1},
            {'producto': 'b', 'cantidad': 1},
        ]
        self.inventario = {'a': 10, 'b': 2.5}

    def test_csv(self):
        self.assertEqual(
            exportar_reporte(self.ventas, self.inventario, 'csv'),
            'producto,cantidad,total\na,1,10.00\nb,3,7.50\n',
        )

    def test_json(self):
        datos = json.loads(exportar_reporte(self.ventas, self.inventario, 'json'))
        self.assertEqual(datos, [
            {'producto': 'a', 'cantidad': 1, 'total': 10.0},
            {'producto': 'b', 'cantidad': 3, 'total': 7.5},
        ])
        self.assertIsInstance(datos[0]['total'], float)
        self.assertIsInstance(datos[1]['total'], float)

    def test_producto_desconocido(self):
        with self.assertRaises(ValueError) as ctx:
            exportar_reporte([{'producto': 'z', 'cantidad': 1}], self.inventario, 'csv')
        self.assertIn('desconocido', str(ctx.exception).lower())

    def test_formato_invalido(self):
        with self.assertRaises(ValueError):
            exportar_reporte(self.ventas, self.inventario, 'xml')


if __name__ == '__main__':
    unittest.main()
