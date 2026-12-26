import unittest

from servicios.ventas import agrupar_ventas


class TestVentas(unittest.TestCase):
    def test_agrupa(self):
        self.assertEqual(
            agrupar_ventas([{'producto': 'a', 'cantidad': 1}, {'producto': 'a', 'cantidad': 2}]),
            {'a': 3},
        )


if __name__ == '__main__':
    unittest.main()
