import unittest

from servicio.validacion import validar_pedido


class TestValidacionBasica(unittest.TestCase):
    def test_pedido_minimo_valido(self):
        pedido = {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 2}]}
        self.assertTrue(validar_pedido(pedido))


if __name__ == '__main__':
    unittest.main()
