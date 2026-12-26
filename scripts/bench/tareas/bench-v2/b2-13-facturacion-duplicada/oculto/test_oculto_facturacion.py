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
