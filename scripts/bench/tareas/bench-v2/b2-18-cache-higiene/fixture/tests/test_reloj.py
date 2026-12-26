import unittest

from cache.reloj import Reloj


class RelojTest(unittest.TestCase):
    def test_avanza(self):
        reloj = Reloj(10)
        reloj.avanzar(5)
        self.assertEqual(reloj.ahora(), 15)
        with self.assertRaises(ValueError):
            reloj.avanzar(-1)
