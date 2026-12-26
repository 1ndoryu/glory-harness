import unittest

from cache.claves import validar_clave, validar_prefijo
from cache.errores import ErrorCache


class ClavesTest(unittest.TestCase):
    def test_validacion(self):
        self.assertEqual(validar_clave('a'), 'a')
        self.assertEqual(validar_prefijo('pre:'), 'pre:')
        for valor in ('', '   ', None, 1):
            with self.assertRaises(ErrorCache):
                validar_clave(valor)
            with self.assertRaises(ErrorCache):
                validar_prefijo(valor)
