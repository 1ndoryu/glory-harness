import unittest

from servicios.auditoria import EVENTOS
from servicios.conciliacion import conciliar


class TestConciliacionOculto(unittest.TestCase):
    def setUp(self):
        EVENTOS.clear()

    def test_conciliados_y_diferencias(self):
        extracto = [
            {'id': 'm1', 'monto': '10.00', 'fecha': '2026-01-02'},
            {'id': 'm2', 'monto': '25.50', 'fecha': '2026-01-03'},
            {'id': 'm3', 'monto': '7.00', 'fecha': '2026-01-04'},
        ]
        libro = [
            {'id': 'm1', 'monto': '10.00', 'fecha': '2026-01-02'},
            {'id': 'm2', 'monto': '25.75', 'fecha': '2026-01-03'},
            {'id': 'm4', 'monto': '3.00', 'fecha': '2026-01-05'},
        ]
        resultado = conciliar(extracto, libro)
        self.assertEqual(resultado['conciliados'], ['m1'])
        self.assertEqual(resultado['diferencias'], [{'id': 'm2', 'extracto': '25.50', 'libro': '25.75'}])
        self.assertEqual(resultado['solo_extracto'], ['m3'])
        self.assertEqual(resultado['solo_libro'], ['m4'])
        self.assertEqual(EVENTOS[-1]['conciliados'], 1)
        self.assertEqual(EVENTOS[-1]['diferencias'], 1)

    def test_tolerancia(self):
        extracto = [{'id': 'a', 'monto': '10.00', 'fecha': '2026-01-01'}]
        libro = [{'id': 'a', 'monto': '10.005', 'fecha': '2026-01-01'}]
        self.assertEqual(conciliar(extracto, libro, 0.01)['conciliados'], ['a'])
        self.assertEqual(conciliar(extracto, libro, 0.001)['diferencias'][0]['id'], 'a')

    def test_id_duplicado(self):
        with self.assertRaises(ValueError):
            conciliar(
                [{'id': 'a', 'monto': 1, 'fecha': 'x'}, {'id': 'a', 'monto': 2, 'fecha': 'x'}],
                [],
            )


if __name__ == '__main__':
    unittest.main()
