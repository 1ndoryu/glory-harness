import unittest

from caja.cierre import formatear_cierre, resumir_caja
from caja.errores import ErrorCaja
from caja.modelo import Movimiento
from caja.parseo import cargar_movimientos


def movimiento(fecha, tipo, importe, concepto="Movimiento", original=None):
    return Movimiento(fecha, tipo, original if original is not None else tipo, importe, concepto)


def error_de(lineas):
    try:
        cargar_movimientos(lineas)
    except ErrorCaja as error:
        return error
    raise AssertionError(f"se esperaba ErrorCaja para {lineas!r}")


def comprobar_error(lineas, linea, motivo):
    error = error_de(lineas)
    if type(error) is not ErrorCaja:
        raise AssertionError(f"tipo de excepción inesperado: {type(error)!r}")
    if error.linea != linea or error.motivo != motivo:
        raise AssertionError(
            f"se esperaba linea={linea} motivo={motivo!r} y llegó "
            f"linea={error.linea} motivo={error.motivo!r}"
        )


class TestParseoOculto(unittest.TestCase):
    def test_carga_conserva_orden_y_omite_blancas(self):
        lineas = [
            "  2026-01-05 | INGRESO | 12.50 | Venta mostrador ",
            "",
            "   ",
            "2024-02-29|gasto|0007.05|Reposición",
            "2026-01-05|Gasto|0.00|Ajuste",
            "2026-01-06|ingreso|00000001.50|Pago   parcial",
        ]
        resultado = cargar_movimientos(lineas)
        self.assertIs(type(resultado), list)
        self.assertEqual(resultado, [
            Movimiento("2026-01-05", "ingreso", "INGRESO", 1250, "Venta mostrador"),
            Movimiento("2024-02-29", "gasto", "gasto", 705, "Reposición"),
            Movimiento("2026-01-05", "gasto", "Gasto", 0, "Ajuste"),
            Movimiento("2026-01-06", "ingreso", "ingreso", 150, "Pago   parcial"),
        ])

    def test_entradas_vacias_y_generadores(self):
        self.assertEqual(cargar_movimientos([]), [])
        self.assertEqual(cargar_movimientos(["", "  ", "\t"]), [])
        self.assertEqual(cargar_movimientos(("2026-01-05|ingreso|1.00|A",))[0].concepto, "A")
        generador = (linea for linea in [
            "2026-01-05|ingreso|1.00|A",
            "2026-01-06|gasto|2.00|B",
        ])
        self.assertEqual(len(cargar_movimientos(generador)), 2)

    def test_campos_invalidos(self):
        casos = [
            "2026-01-05|ingreso|1.00",
            "2026-01-05|ingreso|1.00|A|extra",
            "solo",
            "2026-01-05|ingreso|1.00|A|B|C",
        ]
        for caso in casos:
            comprobar_error([caso], 1, "campos")
        comprobar_error(["", "2026-01-05|ingreso|1.00"], 2, "campos")

    def test_fechas_validas_en_los_bordes(self):
        fechas = ["2024-02-29", "2000-02-29", "1900-02-28", "2100-12-31", "1900-01-01", "2026-04-30"]
        for fecha in fechas:
            movimientos = cargar_movimientos([f"{fecha}|ingreso|1.00|A"])
            self.assertEqual(movimientos[0].fecha, fecha)

    def test_fechas_invalidas(self):
        invalidas = [
            "2026-1-05",
            "2026-01-5",
            "05-01-2026",
            "2026/01/05",
            "2026-01-05x",
            "2023-02-29",
            "1900-02-29",
            "2024-02-30",
            "2026-04-31",
            "2026-13-01",
            "2026-00-10",
            "2026-01-00",
            "1899-12-31",
            "2101-01-01",
            "２０２６-01-05",
            "2026-01-0a",
            "26-01-05-0",
        ]
        for fecha in invalidas:
            comprobar_error([f"{fecha}|ingreso|1.00|A"], 1, "fecha")

    def test_tipos_invalidos(self):
        for tipo in ["entrada", "transferencia", "ingresos", "0", "INGRESÓ", "gastó", "i greso"]:
            comprobar_error([f"2026-01-05|{tipo}|1.00|A"], 1, "tipo")

    def test_importes_invalidos(self):
        invalidos = [
            "10",
            "10.5",
            "10.500",
            ".50",
            "10.",
            "1,00",
            "1 000.00",
            "-1.00",
            "+1.00",
            "1.0a",
            "10000000.00",
            "9999999.999",
            "１２.５０",
            "1e2.00",
            "",
        ]
        for importe in invalidos:
            comprobar_error([f"2026-01-05|ingreso|{importe}|A"], 1, "importe")

    def test_importes_validos_en_los_bordes(self):
        casos = [("0.00", 0), ("9999999.99", 999999999), ("0007.50", 750), ("00000001.50", 150)]
        for importe, esperado in casos:
            movimientos = cargar_movimientos([f"2026-01-05|ingreso|{importe}|A"])
            self.assertEqual(movimientos[0].importe_centavos, esperado)

    def test_concepto_vacio_y_conserva_espacios(self):
        comprobar_error(["2026-01-05|ingreso|1.00|   "], 1, "concepto")
        comprobar_error(["2026-01-05|ingreso|1.00|"], 1, "concepto")
        movimientos = cargar_movimientos(["2026-01-05|ingreso|1.00|  Pago   parcial "])
        self.assertEqual(movimientos[0].concepto, "Pago   parcial")

    def test_prioridad_de_errores(self):
        comprobar_error(["2026-13-01|entrada|abc|"], 1, "fecha")
        comprobar_error(["2026-01-05|entrada|abc|"], 1, "tipo")
        comprobar_error(["2026-01-05|ingreso|abc|"], 1, "importe")
        comprobar_error(["2026-13-01|ingreso|1.00"], 1, "campos")
        comprobar_error(["", "2026-01-05|entrada|1.00|A"], 2, "tipo")

    def test_numero_de_linea_cuenta_blancas_y_validas(self):
        lineas = [
            "2026-01-05|ingreso|1.00|A",
            "",
            "2026-01-06|gasto|1.00|",
            "2026-01-07|ingreso|1.00|C",
        ]
        comprobar_error(lineas, 3, "concepto")


class TestCierreOculto(unittest.TestCase):
    def test_resumir_caja_totales_y_por_dia(self):
        movimientos = [
            movimiento("2026-01-05", "ingreso", 1250, "A"),
            movimiento("2026-01-05", "gasto", 200, "B"),
            movimiento("2026-01-05", "gasto", 50, "C"),
            movimiento("2026-01-06", "ingreso", 999, "D"),
            movimiento("2026-01-07", "gasto", 1000, "E"),
        ]
        original = list(movimientos)
        resumen = resumir_caja(movimientos)
        self.assertIs(type(resumen), dict)
        self.assertEqual(set(resumen.keys()), {"ingresos_centavos", "gastos_centavos", "saldo_centavos", "por_dia"})
        self.assertEqual(resumen, {
            "ingresos_centavos": 2249,
            "gastos_centavos": 1250,
            "saldo_centavos": 999,
            "por_dia": {"2026-01-05": 1000, "2026-01-06": 999, "2026-01-07": -1000},
        })
        self.assertIs(type(resumen["por_dia"]), dict)
        self.assertTrue(all(type(valor) is int for valor in resumen["por_dia"].values()))
        self.assertEqual(movimientos, original)

    def test_resumir_caja_vacio_y_generador(self):
        vacio = resumir_caja([])
        self.assertEqual(vacio, {
            "ingresos_centavos": 0,
            "gastos_centavos": 0,
            "saldo_centavos": 0,
            "por_dia": {},
        })
        generador = (movimiento(f"2026-01-0{dia}", "ingreso", 100) for dia in range(1, 4))
        resumen = resumir_caja(generador)
        self.assertEqual(resumen["ingresos_centavos"], 300)
        self.assertEqual(resumen["por_dia"], {"2026-01-01": 100, "2026-01-02": 100, "2026-01-03": 100})

    def test_formatear_cierre_exacto(self):
        resumen = resumir_caja([
            movimiento("2026-01-07", "gasto", 1000),
            movimiento("2026-01-05", "ingreso", 1250),
            movimiento("2026-01-05", "gasto", 250),
            movimiento("2026-01-06", "ingreso", 999),
        ])
        texto = formatear_cierre(resumen)
        self.assertIs(type(texto), str)
        self.assertEqual(
            texto,
            "TOTAL|2249|1250|999\n2026-01-05|1000\n2026-01-06|999\n2026-01-07|-1000",
        )
        self.assertFalse(texto.endswith("\n"))

    def test_formatear_cierre_ordena_dias_y_no_modifica(self):
        manual = {
            "ingresos_centavos": 5,
            "gastos_centavos": 2,
            "saldo_centavos": 3,
            "por_dia": {"2026-01-07": -1, "2026-01-05": 4},
        }
        copia = {"ingresos_centavos": 5, "gastos_centavos": 2, "saldo_centavos": 3, "por_dia": {"2026-01-07": -1, "2026-01-05": 4}}
        self.assertEqual(formatear_cierre(manual), "TOTAL|5|2|3\n2026-01-05|4\n2026-01-07|-1")
        self.assertEqual(manual, copia)

    def test_formatear_cierre_vacio(self):
        self.assertEqual(formatear_cierre(resumir_caja([])), "")
        self.assertEqual(formatear_cierre({
            "ingresos_centavos": 0,
            "gastos_centavos": 0,
            "saldo_centavos": 0,
            "por_dia": {},
        }), "")


if __name__ == "__main__":
    unittest.main()
