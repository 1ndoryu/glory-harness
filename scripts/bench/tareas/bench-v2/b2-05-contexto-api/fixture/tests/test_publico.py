import unittest

import publico


class TestPublico(unittest.TestCase):
    def test_version_y_cliente(self):
        self.assertEqual(publico.VERSION, '2.4')
        self.assertEqual(publico.crear_cliente('ana')['nombre'], 'ana')


if __name__ == '__main__':
    unittest.main()
