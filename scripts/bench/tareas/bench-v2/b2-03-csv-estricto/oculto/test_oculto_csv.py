import unittest

from importador.csv_parser import parsear_csv
from importador.errores import ErrorCsv
from importador.validador import validar_filas


class TestCsvOculto(unittest.TestCase):
    def test_comillas_comas_y_escape(self):
        self.assertEqual(
            parsear_csv('a,"b,c","d""e"\r\n1,2,3\r\n'),
            [['a', 'b,c', 'd"e'], ['1', '2', '3']],
        )

    def test_salto_dentro_de_comillas(self):
        self.assertEqual(
            parsear_csv('a,"linea1\nlinea2",c\n'),
            [['a', 'linea1\nlinea2', 'c']],
        )

    def test_crlf_dentro_de_comillas_se_conserva(self):
        self.assertEqual(
            parsear_csv('a,"linea1\r\nlinea2",c\r\n'),
            [['a', 'linea1\r\nlinea2', 'c']],
        )

    def test_bom_y_crlf(self):
        self.assertEqual(parsear_csv('\ufeffa,b\r\n1,2\r\n'), [['a', 'b'], ['1', '2']])

    def test_campos_vacios(self):
        self.assertEqual(parsear_csv('a,,c\n'), [['a', '', 'c']])

    def test_comilla_sin_cerrar(self):
        with self.assertRaises(ErrorCsv) as ctx:
            parsear_csv('a,"b\n')
        self.assertIn('comilla', str(ctx.exception).lower())

    def test_comilla_en_campo_sin_comillas(self):
        with self.assertRaises(ErrorCsv):
            parsear_csv('a,b"c\n')

    def test_entrada_no_string(self):
        for texto in (None, b'a,b\n', 123):
            with self.assertRaises(ErrorCsv):
                parsear_csv(texto)

    def test_validar_columnas(self):
        with self.assertRaises(ErrorCsv) as ctx:
            validar_filas([['a', 'b'], ['1']], 2)
        self.assertIn('2', str(ctx.exception))

    def test_columnas_invalidas(self):
        for n in (0, -1, True, "2", None):
            with self.assertRaises(ErrorCsv):
                validar_filas([], n)


if __name__ == '__main__':
    unittest.main()
