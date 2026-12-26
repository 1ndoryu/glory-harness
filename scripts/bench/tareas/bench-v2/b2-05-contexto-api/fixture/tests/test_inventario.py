import unittest

from servicios.inventario import precios_por_producto


class TestInventario(unittest.TestCase):
    def test_precios(self):
        self.assertEqual(precios_por_producto({'a': 2}), {'a': 2.0})


if __name__ == '__main__':
    unittest.main()
