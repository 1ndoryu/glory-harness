import unittest

from plantillas.motor import render


class TestMotor(unittest.TestCase):
    def test_variable_simple(self):
        self.assertEqual(render('Hola {{nombre}}', {'nombre': 'Ana'}), 'Hola Ana')

    def test_texto_sin_variables(self):
        self.assertEqual(render('hola', {}), 'hola')


if __name__ == '__main__':
    unittest.main()
