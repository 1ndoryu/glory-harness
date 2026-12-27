import unittest
from datetime import date

from calendario.errores import ErrorRango
from calendario.fechas import parsear_fecha
from calendario.rango import parsear_rango


class TestRangoOculto(unittest.TestCase):
    def test_mes_bisiesto(self):
        self.assertEqual(parsear_rango('2024-02'), (date(2024, 2, 1), date(2024, 2, 29)))
        self.assertEqual(parsear_rango('2023-02'), (date(2023, 2, 1), date(2023, 2, 28)))

    def test_rango_invertido(self):
        with self.assertRaises(ErrorRango):
            parsear_rango('2026-02-01..2026-01-01')

    def test_formatos_invalidos(self):
        for texto in ('2026/01/01', '2026-1-1', '2026-13', '2026-02-30', '2026-01-01..'):
            with self.assertRaises(ErrorRango):
                parsear_rango(texto)

    def test_fecha_bisiesta(self):
        self.assertEqual(parsear_fecha('2024-02-29'), date(2024, 2, 29))
        with self.assertRaises(ErrorRango):
            parsear_fecha('2023-02-29')

    def test_digitos_no_ascii(self):
        for texto in ('٢٠٢٤-٠١-٠١', '２０２４-０１-０１'):
            with self.assertRaises(ErrorRango):
                parsear_fecha(texto)
        with self.assertRaises(ErrorRango):
            parsear_rango('٢٠٢٤-٠١-٠١..٢٠٢٤-٠١-٠٢')

    def test_tipos_invalidos(self):
        for texto in (None, 20240229, b'2024-02-29', ['2024-02-29']):
            with self.assertRaises(ErrorRango):
                parsear_fecha(texto)
        for texto in (None, 20240229, b'2024-02-29'):
            with self.assertRaises(ErrorRango):
                parsear_rango(texto)

    def test_extremos_mes(self):
        self.assertEqual(parsear_rango('2024-02..2024-03'), (date(2024, 2, 1), date(2024, 3, 31)))
        self.assertEqual(parsear_rango('2024-02-15..2024-03'), (date(2024, 2, 15), date(2024, 3, 31)))
        self.assertEqual(parsear_rango('2024-02..2024-03-15'), (date(2024, 2, 1), date(2024, 3, 15)))
        self.assertEqual(parsear_rango('2024-02..2024-02'), (date(2024, 2, 1), date(2024, 2, 29)))
        with self.assertRaises(ErrorRango):
            parsear_rango('2024-03..2024-02')

    def test_rango_valido(self):
        self.assertEqual(
            parsear_rango('2024-01-31..2024-02-01'),
            (date(2024, 1, 31), date(2024, 2, 1)),
        )


if __name__ == '__main__':
    unittest.main()
