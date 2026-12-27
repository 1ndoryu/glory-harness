import unittest
from api import ventas_por_cliente
from reportes import generar_reporte

class OcultoReportesTest(unittest.TestCase):
    def test_orden_y_participacion(self):
        ventas = [
            {"cliente": "b", "monto": 100},
            {"cliente": "a", "monto": 300},
            {"cliente": "b", "monto": 100},
        ]
        original = [dict(v) for v in ventas]
        reporte = generar_reporte(ventas)
        self.assertEqual(ventas, original)
        self.assertEqual(reporte, [
            {"cliente": "a", "total": 300, "participacion": 60.0},
            {"cliente": "b", "total": 200, "participacion": 40.0},
        ])

    def test_empate_por_cliente(self):
        reporte = generar_reporte([{"cliente": "z", "monto": 50}, {"cliente": "a", "monto": 50}])
        self.assertEqual([f["cliente"] for f in reporte], ["a", "z"])

    def test_participacion_half_up(self):
        reporte = generar_reporte([{"cliente": "a", "monto": 1}, {"cliente": "b", "monto": 799}])
        self.assertEqual(reporte[0], {"cliente": "b", "total": 799, "participacion": 99.88})
        self.assertEqual(reporte[1], {"cliente": "a", "total": 1, "participacion": 0.13})

    def test_total_cero(self):
        reporte = generar_reporte([{"cliente": "a", "monto": 0}, {"cliente": "b", "monto": 0}])
        self.assertEqual([f["participacion"] for f in reporte], [0.0, 0.0])

    def test_entrada_invalida(self):
        for ventas in (
            None,
            123,
            [1],
            [{"cliente": "", "monto": 1}],
            [{"cliente": "a", "monto": -1}],
            [{"cliente": "a", "monto": True}],
            [{"cliente": "a", "monto": 1.5}],
            [{"cliente": "a"}],
        ):
            with self.assertRaises(ValueError):
                generar_reporte(ventas)

    def test_vacio(self):
        self.assertEqual(generar_reporte([]), [])

    def test_generador(self):
        ventas = (v for v in [{"cliente": "a", "monto": 10}, {"cliente": "b", "monto": 20}])
        self.assertEqual(generar_reporte(ventas), [
            {"cliente": "b", "total": 20, "participacion": 66.67},
            {"cliente": "a", "total": 10, "participacion": 33.33},
        ])

    def test_api_congelada(self):
        self.assertEqual(ventas_por_cliente([{"cliente": "x", "monto": 2}]), {"x": 2})
