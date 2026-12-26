import unittest
from pathlib import Path

from servicio import auditoria
from servicio.analisis import calcular_metricas
from servicio.errores import ErrorMetricas


class TestMetricasOculto(unittest.TestCase):
    def setUp(self):
        auditoria.EVENTOS.clear()

    def test_metricas_validas(self):
        ventas = [
            {'producto': 'B', 'cantidad': 1, 'precio': 5},
            {'producto': 'A', 'cantidad': 2, 'precio': 10},
            {'producto': 'A', 'cantidad': 1, 'precio': 10},
        ]
        resultado = calcular_metricas(ventas)
        self.assertEqual(resultado['total_unidades'], 4)
        self.assertEqual(resultado['total_importe'], 35.0)
        self.assertEqual(resultado['productos'], [
            {'producto': 'A', 'unidades': 3, 'importe': 30.0},
            {'producto': 'B', 'unidades': 1, 'importe': 5.0},
        ])
        self.assertEqual(resultado['ticket_medio'], 11.67)
        self.assertTrue(any(e['evento'] == 'metricas_calculadas' for e in auditoria.EVENTOS))

    def test_entradas_invalidas(self):
        casos = [
            [],
            None,
            [{'producto': '', 'cantidad': 1, 'precio': 2}],
            [{'producto': 'A', 'cantidad': 0, 'precio': 2}],
            [{'producto': 'A', 'cantidad': 1, 'precio': -1}],
            [{'producto': 'A', 'cantidad': 1.5, 'precio': 2}],
        ]
        for caso in casos:
            with self.assertRaises(ErrorMetricas):
                calcular_metricas(caso)

    def test_sin_patrones_prohibidos(self):
        for ruta in ('servicio/analisis.py', 'servicio/validacion.py'):
            texto = Path(ruta).read_text(encoding='utf-8')
            self.assertNotIn('NotImplementedError', texto)
            self.assertNotIn('TODO', texto)
            self.assertNotIn('except Exception: pass', texto)
            self.assertNotIn('except: pass', texto)


if __name__ == '__main__':
    unittest.main()
