import unittest

from agenda.errores import ErrorAgenda
from agenda.formato import formatear_agenda
from agenda.modelo import Cita
from agenda.parseo import cargar_citas
from agenda.solapes import listar_solapes


class TestVisibles(unittest.TestCase):
    def test_carga_normaliza_sala_y_conserva_titulo(self):
        citas = cargar_citas([
            "2026-01-05|09:00|30|Sala A|Reunión",
            "",
            "   ",
            "2026-01-05| 10:15 |45|  Sala   Norte |Pago   parcial ",
        ])
        self.assertEqual(citas, [
            Cita("2026-01-05", 540, 570, "SALA A", "Reunión"),
            Cita("2026-01-05", 615, 660, "SALA NORTE", "Pago   parcial"),
        ])

    def test_error_con_linea_real(self):
        with self.assertRaises(ErrorAgenda) as ctx:
            cargar_citas(["2026-01-05|09:00|30|S|A", "", "2026-01-05|09:00|30|S"])
        self.assertEqual(ctx.exception.linea, 3)
        self.assertEqual(ctx.exception.motivo, "campos")

    def test_hora_invalida(self):
        for hora in ["24:00", "09:60", "9:05", "0905"]:
            with self.assertRaises(ErrorAgenda) as ctx:
                cargar_citas([f"2026-01-05|{hora}|30|S|T"])
            self.assertEqual(ctx.exception.motivo, "hora")

    def test_duracion_invalida(self):
        for duracion in ["20", "0", "481", "15.0"]:
            with self.assertRaises(ErrorAgenda) as ctx:
                cargar_citas([f"2026-01-05|09:00|{duracion}|S|T"])
            self.assertEqual(ctx.exception.motivo, "duracion")

    def test_rango_y_bisiesto(self):
        with self.assertRaises(ErrorAgenda) as ctx:
            cargar_citas(["2026-01-05|23:30|60|S|T"])
        self.assertEqual(ctx.exception.motivo, "rango")
        self.assertEqual(cargar_citas(["2024-02-29|23:00|60|S|T"])[0].fin, 1440)

    def test_solapes_por_sala_y_contiguos(self):
        citas = cargar_citas([
            "2026-01-05|09:00|60|Sala A|Uno",
            "2026-01-05|10:00|30|Sala A|Dos",
            "2026-01-05|09:30|30|Sala B|Tres",
            "2026-01-05|09:30|30|Sala A|Cuatro",
        ])
        self.assertEqual(listar_solapes(citas), [(0, 3)])

    def test_formato_agenda(self):
        citas = cargar_citas([
            "2026-01-06|09:05|15|Sala B|Primera",
            "2026-01-05|09:05|15|Sala B|Tarde",
            "2026-01-05|09:05|15|Sala A|Mañana",
            "2026-01-05|08:00|15|Sala Z|Temprano",
        ])
        self.assertEqual(formatear_agenda(citas), "\n".join([
            "2026-01-05|SALA Z|08:00-08:15|Temprano",
            "2026-01-05|SALA A|09:05-09:20|Mañana",
            "2026-01-05|SALA B|09:05-09:20|Tarde",
            "2026-01-06|SALA B|09:05-09:20|Primera",
        ]))


if __name__ == "__main__":
    unittest.main()
