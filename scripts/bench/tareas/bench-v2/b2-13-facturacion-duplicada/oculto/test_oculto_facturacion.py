import unittest

from facturacion.auditoria import limpiar, listar
from facturacion.cobros import PasarelaCobro
from facturacion.repositorio import RepositorioFacturas
from facturacion.servicio import ServicioFacturacion


class OcultoFacturacionTest(unittest.TestCase):
    def setUp(self):
        limpiar()
        self.repositorio = RepositorioFacturas()
        self.pasarela = PasarelaCobro()
        self.servicio = ServicioFacturacion(self.repositorio, self.pasarela)

    def test_crear_duplicada_no_cobra_ni_audita(self):
        self.servicio.crear('f1', 'acme', 1000)
        with self.assertRaises(ValueError):
            self.servicio.crear('f1', 'acme', 1000)
        self.assertEqual(self.pasarela.listar(), [])
        self.assertEqual(len(listar()), 1)

    def test_reintentar_tras_timeout_no_duplica(self):
        self.servicio.crear('f1', 'acme', 1000)
        self.pasarela.cobrar('f1', 1000)
        nuevo = ServicioFacturacion(self.repositorio, self.pasarela)
        pagada = nuevo.reintentar('f1')
        self.assertEqual(pagada.estado, 'pagada')
        self.assertEqual(len(self.pasarela.listar()), 1)
        self.assertEqual([r['evento'] for r in listar()], ['factura_creada', 'factura_pagada'])

    def test_reintentar_pagada_no_audita(self):
        self.servicio.crear('f1', 'acme', 1000)
        self.servicio.reintentar('f1')
        self.servicio.reintentar('f1')
        self.assertEqual(len(listar()), 2)

    def test_reintentar_inexistente(self):
        with self.assertRaises(KeyError):
            self.servicio.reintentar('nope')

    def test_pasarela_idempotente(self):
        self.assertEqual(self.pasarela.cobrar('f1', 1000), 1000)
        self.assertEqual(self.pasarela.cobrar('f1', 1000), 1000)
        self.assertEqual(len(self.pasarela.listar()), 1)
        self.assertTrue(self.pasarela.ya_cobrada('f1'))

    def test_pasarela_conserva_primer_cobro(self):
        self.assertEqual(self.pasarela.cobrar('f1', 1000), 1000)
        self.assertEqual(self.pasarela.cobrar('f1', 999), 1000)
        self.assertEqual(self.pasarela.listar(), [{'factura_id': 'f1', 'monto_centavos': 1000}])

    def test_pasarela_listar_ordenado(self):
        self.pasarela.cobrar('f2', 200)
        self.pasarela.cobrar('f1', 100)
        self.assertEqual([c['factura_id'] for c in self.pasarela.listar()], ['f1', 'f2'])

    def test_reintentar_pendiente_cobra_y_audita_una_vez(self):
        self.servicio.crear('f1', 'acme', 1000)
        pagada = self.servicio.reintentar('f1')
        self.assertEqual(pagada.estado, 'pagada')
        self.assertEqual(len(self.pasarela.listar()), 1)
        self.assertEqual([r['evento'] for r in listar()], ['factura_creada', 'factura_pagada'])

    def test_crear_duplicada_tras_pagar_no_cambia_nada(self):
        self.servicio.crear('f1', 'acme', 1000)
        self.servicio.reintentar('f1')
        with self.assertRaises(ValueError):
            self.servicio.crear('f1', 'otro', 500)
        self.assertEqual(self.repositorio.obtener('f1').estado, 'pagada')
        self.assertEqual(len(self.pasarela.listar()), 1)
        self.assertEqual(len(listar()), 2)
