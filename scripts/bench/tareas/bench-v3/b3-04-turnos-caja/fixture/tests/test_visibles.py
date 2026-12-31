import unittest

from caja.cierre import formatear_cierre, resumir_caja
from caja.errores import ErrorCaja
from caja.modelo import Movimiento
from caja.parseo import cargar_movimientos


class TestVisibles(unittest.TestCase):
    def test_carga_basica(self):
        movimientos = cargar_movimientos([
            "2026-01-05|ingreso|12.50|Venta",
            "",
            "2026-01-05|gasto|2.00|Compra",
        ])
        self.assertEqual(movimientos, [
            Movimiento("2026-01-05", "ingreso", "ingreso", 1250, "Venta"),
            Movimiento("2026-01-05", "gasto", "gasto", 200, "Compra"),
        ])

    def test_normaliza_tipo_y_conserva_original(self):
        movimientos = cargar_movimientos(["2026-01-05|  INGRESO |1.00|A"])
        self.assertEqual(movimientos[0].tipo, "ingreso")
        self.assertEqual(movimientos[0].tipo_original, "INGRESO")

    def test_resumen_y_cierre(self):
        movimientos = cargar_movimientos([
            "2026-01-06|ingreso|5.00|A",
            "2026-01-05|gasto|1.25|B",
            "2026-01-05|ingreso|2.00|C",
        ])
        resumen = resumir_caja(movimientos)
        self.assertEqual(resumen, {
            "ingresos_centavos": 700,
            "gastos_centavos": 125,
            "saldo_centavos": 575,
            "por_dia": {"2026-01-05": 75, "2026-01-06": 500},
        })
        self.assertEqual(
            formatear_cierre(resumen),
            "TOTAL|700|125|575\n2026-01-05|75\n2026-01-06|500",
        )

    def test_cierre_vacio(self):
        self.assertEqual(formatear_cierre(resumir_caja([])), "")

    def test_error_de_contrato(self):
        with self.assertRaises(ErrorCaja) as ctx:
            cargar_movimientos(["2026-01-05|ingreso|1.00|A", "2026-02-30|ingreso|1.00|B"])
        self.assertEqual(ctx.exception.linea, 2)
        self.assertEqual(ctx.exception.motivo, "fecha")
