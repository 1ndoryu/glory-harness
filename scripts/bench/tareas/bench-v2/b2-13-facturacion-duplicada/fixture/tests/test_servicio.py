import unittest

from facturacion.auditoria import limpiar, listar
from facturacion.cobros import PasarelaCobro
from facturacion.repositorio import RepositorioFacturas
from facturacion.servicio import ServicioFacturacion


class ServicioFacturacionTest(unittest.TestCase):
    def setUp(self):
        limpiar()
        self.repositorio = RepositorioFacturas()
        self.pasarela = PasarelaCobro()
        self.servicio = ServicioFacturacion(self.repositorio, self.pasarela)

    def test_crear_no_cobra(self):
        factura = self.servicio.crear('f1', 'acme', 1000)
        self.assertEqual(factura.estado, 'pendiente')
        self.assertEqual(self.pasarela.listar(), [])

    def test_reintentar_cobra_una_sola_vez(self):
        self.servicio.crear('f1', 'acme', 1000)
        self.servicio.reintentar('f1')
        self.servicio.reintentar('f1')
        self.assertEqual(len(self.pasarela.listar()), 1)
        self.assertEqual([r['evento'] for r in listar()], ['factura_creada', 'factura_pagada'])
