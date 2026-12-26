import unittest

from facturacion.api import crear_factura, reintentar_factura
from facturacion.auditoria import limpiar
from facturacion.cobros import PasarelaCobro
from facturacion.repositorio import RepositorioFacturas
from facturacion.servicio import ServicioFacturacion


class ApiTest(unittest.TestCase):
    def setUp(self):
        limpiar()
        self.servicio = ServicioFacturacion(RepositorioFacturas(), PasarelaCobro())

    def test_api_crea_y_reintenta(self):
        factura = crear_factura(self.servicio, 'f1', 'acme', 500)
        self.assertEqual(factura.estado, 'pendiente')
        pagada = reintentar_factura(self.servicio, 'f1')
        self.assertEqual(pagada.estado, 'pagada')
