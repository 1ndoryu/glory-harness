import unittest

from plantillas.errores import ErrorPlantilla
from plantillas.motor import render


class TestPlantillasOculto(unittest.TestCase):
    def test_espacios_y_filtros(self):
        self.assertEqual(render('Hola {{ nombre }}', {'nombre': 'Ana'}), 'Hola Ana')
        self.assertEqual(render('{{ nombre|mayusculas }}', {'nombre': 'ana'}), 'ANA')
        self.assertEqual(render('{{ nombre|minusculas }}', {'nombre': 'ANA'}), 'ana')
        self.assertEqual(render('{{ nombre|recortar }}', {'nombre': '  Ana  '}), 'Ana')

    def test_variable_ausente(self):
        with self.assertRaises(ErrorPlantilla):
            render('Hola {{nombre}}', {})

    def test_filtro_desconocido(self):
        with self.assertRaises(ErrorPlantilla):
            render('{{ nombre|inventado }}', {'nombre': 'Ana'})

    def test_sin_cierre(self):
        with self.assertRaises(ErrorPlantilla):
            render('Hola {{nombre', {'nombre': 'Ana'})


if __name__ == '__main__':
    unittest.main()
