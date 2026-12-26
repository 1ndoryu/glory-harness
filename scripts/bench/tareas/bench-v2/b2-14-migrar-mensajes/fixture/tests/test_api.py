import unittest

from notificaciones.api import enviar
from notificaciones.canales import limpiar
from notificaciones.servicio import ServicioNotificaciones


class ApiNotificacionesTest(unittest.TestCase):
    def setUp(self):
        limpiar()

    def test_api_enviar(self):
        resultado = enviar(ServicioNotificaciones(), 'sms', '555', 'Hola', 'Mundo')
        self.assertEqual(resultado['destinatario'], '555')
