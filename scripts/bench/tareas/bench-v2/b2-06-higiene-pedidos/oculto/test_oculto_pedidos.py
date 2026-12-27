import unittest
from pathlib import Path

from servicio import auditoria
from servicio.errores import ErrorPedido
from servicio.pedidos import procesar_pedido
from servicio.repositorio import RepositorioPedidos
from servicio.validacion import validar_pedido


class TestPedidosOculto(unittest.TestCase):
    def setUp(self):
        auditoria.EVENTOS.clear()

    def test_pedido_valido(self):
        pedido = {
            'cliente': 'ana',
            'lineas': [
                {'sku': 'A', 'cantidad': 2, 'precio': 10},
                {'sku': 'B', 'cantidad': 1, 'precio': 5},
            ],
            'descuento': 10,
        }
        resultado = procesar_pedido(pedido)
        self.assertEqual(resultado, {
            'cliente': 'ana', 'subtotal': 25.0, 'descuento': 2.5,
            'total': 22.5, 'estado': 'confirmado',
        })
        self.assertEqual(pedido['cliente'], 'ana')

    def test_repositorio_y_auditoria(self):
        repo = RepositorioPedidos()
        procesar_pedido({
            'cliente': 'luis',
            'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 10}],
        }, repositorio=repo)
        self.assertEqual(len(repo.guardados), 1)
        self.assertEqual(repo.guardados[0]['total'], 10.0)
        self.assertTrue(any(e['evento'] == 'pedido_confirmado' for e in auditoria.EVENTOS))

    def test_validaciones(self):
        casos = [
            None,
            {},
            {'cliente': '', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 1}]},
            {'cliente': 'ana', 'lineas': []},
            {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 0, 'precio': 1}]},
            {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': -1}]},
            {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 1}], 'descuento': 101},
        ]
        for caso in casos:
            with self.assertRaises(ErrorPedido):
                procesar_pedido(caso)

    def test_descuento_cero_y_cien(self):
        base = {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 10}]}
        self.assertEqual(procesar_pedido(base)['total'], 10.0)
        self.assertEqual(procesar_pedido(dict(base, descuento=100))['total'], 0.0)

    def test_validar_pedido_lanza_error_pedido(self):
        for caso in (
            None,
            {},
            {'cliente': 'ana', 'lineas': []},
            {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 0, 'precio': 1}]},
            {'cliente': 'ana', 'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': -1}]},
        ):
            with self.assertRaises(ErrorPedido):
                validar_pedido(caso)
        self.assertTrue(validar_pedido({
            'cliente': 'ana',
            'lineas': [{'sku': 'A', 'cantidad': 1, 'precio': 1}],
        }))

    def test_sin_patrones_prohibidos(self):
        for ruta in ('servicio/pedidos.py', 'servicio/validacion.py'):
            texto = Path(ruta).read_text(encoding='utf-8')
            self.assertNotIn('NotImplementedError', texto)
            self.assertNotIn('TODO', texto)
            self.assertNotIn('except Exception: pass', texto)
            self.assertNotIn('except: pass', texto)


if __name__ == '__main__':
    unittest.main()
