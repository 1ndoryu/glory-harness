import unittest

from motor.reporte import formatear


class TestReporte(unittest.TestCase):
    def test_formato_dos_decimales(self):
        self.assertEqual(formatear(13), 'Total: 13.00')


if __name__ == '__main__':
    unittest.main()
