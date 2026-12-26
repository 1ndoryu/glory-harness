import unittest

from motor.servicio import procesar


class TestServicio(unittest.TestCase):
    def test_procesar_lineas(self):
        self.assertEqual(procesar(['2=5', '1=3']), 13)

    def test_ignora_vacias(self):
        self.assertEqual(procesar(['2=5', '', '1=3']), 13)


if __name__ == '__main__':
    unittest.main()
