import unittest

import publico


class TestPublico(unittest.TestCase):
    def test_version_y_reporte(self):
        self.assertEqual(publico.VERSION, '1.7')
        self.assertEqual(publico.crear_reporte('x', [])['version'], '1.7')


if __name__ == '__main__':
    unittest.main()
