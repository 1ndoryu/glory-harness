import unittest

from agenda.errores import ErrorAgenda
from agenda.formato import formatear_agenda
from agenda.modelo import Cita
from agenda.parseo import cargar_citas
from agenda.solapes import listar_solapes


def cita(fecha="2026-01-05", inicio=540, fin=600, sala="SALA A", titulo="Cita"):
    return Cita(fecha, inicio, fin, sala, titulo)


def error_de(lineas):
    try:
        cargar_citas(lineas)
    except ErrorAgenda as error:
        return error
    raise AssertionError(f"se esperaba ErrorAgenda para {lineas!r}")


def comprobar_error(lineas, linea, motivo):
    error = error_de(lineas)
    if type(error) is not ErrorAgenda:
        raise AssertionError(f"tipo de excepción inesperado: {type(error)!r}")
    if error.linea != linea or error.motivo != motivo:
        raise AssertionError(
            f"se esperaba linea={linea} motivo={motivo!r} y llegó "
            f"linea={error.linea} motivo={error.motivo!r}"
        )


class TestParseoOculto(unittest.TestCase):
    def test_carga_conserva_orden_y_normaliza(self):
        lineas = [
            "  2026-01-05 | 09:05 | 30 |  Sala   Norte  |  Pago   parcial ",
            "",
            "   ",
            "2024-02-29|23:00|60|aula ñ|Fin de día",
            "2026-01-05|00:00|480|S-1|Jornada",
            "2099-12-31|22:00|120|Z|Última",
        ]
        resultado = cargar_citas(lineas)
        self.assertIs(type(resultado), list)
        self.assertEqual(resultado, [
            Cita("2026-01-05", 545, 575, "SALA NORTE", "Pago   parcial"),
            Cita("2024-02-29", 1380, 1440, "AULA ñ", "Fin de día"),
            Cita("2026-01-05", 0, 480, "S-1", "Jornada"),
            Cita("2099-12-31", 1320, 1440, "Z", "Última"),
        ])

    def test_entradas_vacias_y_generadores(self):
        self.assertEqual(cargar_citas([]), [])
        self.assertEqual(cargar_citas(["", "  ", "\t"]), [])
        tupla = ("2026-01-05|09:00|15|S|A",)
        self.assertEqual(cargar_citas(tupla)[0].titulo, "A")
        generador = (linea for linea in [
            "2026-01-05|09:00|15|S|A",
            "2026-01-06|10:00|30|S|B",
        ])
        self.assertEqual(len(cargar_citas(generador)), 2)

    def test_campos_invalidos(self):
        casos = [
            "2026-01-05|09:00|30|S",
            "2026-01-05|09:00|30|S|T|extra",
            "solo",
            "2026-01-05|09:00|30|S|T|X",
        ]
        for caso in casos:
            comprobar_error([caso], 1, "campos")
        comprobar_error(["", "2026-01-05|09:00|30"], 2, "campos")

    def test_fechas_validas_en_los_bordes(self):
        fechas = ["2000-02-29", "2004-02-29", "2024-02-29", "2096-02-29",
                  "2000-01-01", "2099-12-31", "2026-04-30", "2026-12-31"]
        for fecha in fechas:
            citas = cargar_citas([f"{fecha}|09:00|15|S|A"])
            self.assertEqual(citas[0].fecha, fecha)

    def test_fechas_invalidas(self):
        invalidas = [
            "1999-12-31", "2100-01-01", "2100-02-29", "2023-02-29",
            "2026-02-29", "2026-04-31", "2026-13-01", "2026-00-10",
            "2026-01-00", "2026-1-05", "2026-01-5", "05-01-2026",
            "2026/01/05", "2026-01-05x", "２０２６-01-05", "2026-01-0a",
            "26-01-05-0", "2026-01-32", "2000-02-30", "2024-02-30",
        ]
        for fecha in invalidas:
            comprobar_error([f"{fecha}|09:00|15|S|A"], 1, "fecha")

    def test_horas_validas(self):
        casos = [("00:00", 0), ("23:30", 1410), ("09:05", 545), ("12:30", 750), ("23:00", 1380)]
        for hora, inicio in casos:
            citas = cargar_citas([f"2026-01-05|{hora}|15|S|A"])
            self.assertEqual(citas[0].inicio, inicio)
            self.assertEqual(citas[0].fin, inicio + 15)
        comprobar_error(["2026-01-05|23:59|15|S|A"], 1, "rango")

    def test_horas_invalidas(self):
        invalidas = [
            "24:00", "23:60", "09:60", "9:05", "09:5", "0905", "09-05",
            "09:05:00", "-1:00", "ab:cd", "１２:００", "09:0a", "09:05x",
        ]
        for hora in invalidas:
            comprobar_error([f"2026-01-05|{hora}|15|S|A"], 1, "hora")

    def test_duraciones_validas(self):
        casos = [("15", 15), ("480", 480), ("0015", 15), ("030", 30), ("0450", 450)]
        for duracion, minutos in casos:
            citas = cargar_citas([f"2026-01-05|09:00|{duracion}|S|A"])
            self.assertEqual(citas[0].fin, 540 + minutos)

    def test_duraciones_invalidas(self):
        invalidas = ["0", "14", "16", "481", "-15", "+15", "15.0", "15m", "abc", "", "１５", "1 5", "0150.0"]
        for duracion in invalidas:
            comprobar_error([f"2026-01-05|09:00|{duracion}|S|A"], 1, "duracion")

    def test_rango_no_cruza_medianoche(self):
        comprobar_error(["2026-01-05|23:30|60|S|A"], 1, "rango")
        comprobar_error(["2026-01-05|20:00|480|S|A"], 1, "rango")
        self.assertEqual(cargar_citas(["2026-01-05|23:45|15|S|A"])[0].fin, 1440)
        self.assertEqual(cargar_citas(["2026-01-05|23:00|60|S|A"])[0].fin, 1440)

    def test_sala_normaliza_y_vacia(self):
        comprobar_error(["2026-01-05|09:00|15|   |T"], 1, "sala")
        comprobar_error(["2026-01-05|09:00|15||T"], 1, "sala")
        casos = [("  Sala   Norte ", "SALA NORTE"), ("a\tb", "A B"), ("aula ñ", "AULA ñ"),
                 ("x1-y", "X1-Y"), ("  sala  ", "SALA")]
        for sala, esperada in casos:
            citas = cargar_citas([f"2026-01-05|09:00|15|{sala}|T"])
            self.assertEqual(citas[0].sala, esperada)

    def test_titulo_conserva_y_vacio(self):
        comprobar_error(["2026-01-05|09:00|15|S|   "], 1, "titulo")
        comprobar_error(["2026-01-05|09:00|15|S|"], 1, "titulo")
        citas = cargar_citas(["2026-01-05|09:00|15|S|  Pago   parcial "])
        self.assertEqual(citas[0].titulo, "Pago   parcial")

    def test_prioridad_de_errores(self):
        comprobar_error(["2026-13-01|25:00|abc||"], 1, "fecha")
        comprobar_error(["2026-01-05|25:00|abc||"], 1, "hora")
        comprobar_error(["2026-01-05|09:00|abc||"], 1, "duracion")
        comprobar_error(["2026-01-05|23:30|60|   |T"], 1, "rango")
        comprobar_error(["2026-01-05|09:00|30|   |   "], 1, "sala")
        comprobar_error(["2026-01-05|09:00|30|S|   "], 1, "titulo")
        comprobar_error(["2026-13-01|09:00|30|S|T|X"], 1, "campos")
        comprobar_error(["", "2026-01-05|24:00|30|S|T"], 2, "hora")

    def test_numero_de_linea_cuenta_blancas_y_validas(self):
        lineas = [
            "2026-01-05|09:00|30|S|A",
            "",
            "2026-01-06|09:00|30|S|",
            "2026-01-07|09:00|30|S|C",
        ]
        comprobar_error(lineas, 3, "titulo")
        comprobar_error(["", "", "2026-01-05|09:00|30"], 3, "campos")


class TestSolapesOculto(unittest.TestCase):
    def test_solapes_misma_sala_y_orden(self):
        citas = [
            cita("2026-01-05", 540, 660, "SALA A", "0"),
            cita("2026-01-05", 600, 720, "SALA A", "1"),
            cita("2026-01-05", 660, 700, "SALA A", "2"),
            cita("2026-01-05", 550, 560, "SALA B", "3"),
            cita("2026-01-06", 540, 660, "SALA A", "4"),
            cita("2026-01-05", 540, 660, "SALA A", "5"),
        ]
        resultado = listar_solapes(citas)
        self.assertIs(type(resultado), list)
        self.assertEqual(resultado, [(0, 1), (0, 5), (1, 2), (1, 5)])
        self.assertTrue(all(type(par) is tuple and len(par) == 2 for par in resultado))
        self.assertTrue(all(type(i) is int and type(j) is int for i, j in resultado))

    def test_contiguos_y_vacio(self):
        citas = [
            cita("2026-01-05", 540, 600, "SALA A", "a"),
            cita("2026-01-05", 600, 660, "SALA A", "b"),
        ]
        self.assertEqual(listar_solapes(citas), [])
        self.assertEqual(listar_solapes([]), [])
        self.assertEqual(listar_solapes(iter(citas)), [])

    def test_contencion_y_mismo_inicio(self):
        citas = [
            cita("2026-01-05", 540, 720, "S1", "a"),
            cita("2026-01-05", 600, 660, "S1", "b"),
            cita("2026-01-05", 540, 720, "S1", "c"),
        ]
        self.assertEqual(listar_solapes(citas), [(0, 1), (0, 2), (1, 2)])

    def test_generador_y_no_modifica(self):
        citas = [
            cita("2026-01-05", 540, 600, "S1", "a"),
            cita("2026-01-05", 570, 630, "S1", "b"),
        ]
        copia = list(citas)
        self.assertEqual(listar_solapes(iter(citas)), [(0, 1)])
        self.assertEqual(citas, copia)


class TestFormatoOculto(unittest.TestCase):
    def test_formatear_ordena_y_formatea(self):
        citas = [
            cita("2026-01-06", 545, 560, "SALA B", "Primera"),
            cita("2026-01-05", 545, 560, "SALA B", "Tarde"),
            cita("2026-01-05", 545, 560, "SALA A", "Mañana"),
            cita("2026-01-05", 480, 495, "SALA Z", "Temprano"),
            cita("2026-01-05", 1320, 1440, "SALA A", "Cierre"),
            cita("2026-01-05", 0, 15, "SALA A", "Medianoche"),
        ]
        texto = formatear_agenda(citas)
        self.assertIs(type(texto), str)
        self.assertEqual(texto, "\n".join([
            "2026-01-05|SALA A|00:00-00:15|Medianoche",
            "2026-01-05|SALA Z|08:00-08:15|Temprano",
            "2026-01-05|SALA A|09:05-09:20|Mañana",
            "2026-01-05|SALA B|09:05-09:20|Tarde",
            "2026-01-05|SALA A|22:00-24:00|Cierre",
            "2026-01-06|SALA B|09:05-09:20|Primera",
        ]))
        self.assertFalse(texto.endswith("\n"))

    def test_vacio_generador_y_no_modifica(self):
        self.assertEqual(formatear_agenda([]), "")
        lista = [
            cita("2026-01-05", 600, 630, "S", "B"),
            cita("2026-01-05", 600, 630, "S", "A"),
        ]
        copia = list(lista)
        self.assertEqual(
            formatear_agenda(iter(lista)),
            "2026-01-05|S|10:00-10:30|A\n2026-01-05|S|10:00-10:30|B",
        )
        self.assertEqual(lista, copia)


if __name__ == "__main__":
    unittest.main()
