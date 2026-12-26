import unittest

from servicio.validacion import validar_pedido


class TestValidacion(unittest.TestCase):
    def test_cliente_y_lineas(self):
        self.assertTrue(validar_pedido({
            'cliente': 'luis',
            'lineas': [{'sku': 'B', 'cantidad': 2, 'precio': 3}],
        }))


if __name__ == '__main__':
    unittest.main()
