import unittest

from notificaciones.canales import limpiar
from notificaciones.servicio import ServicioNotificaciones


class ServicioNotificacionesTest(unittest.TestCase):
    def setUp(self):
        limpiar()

    def test_enviar_tupla(self):
        resultado = ServicioNotificaciones().enviar('email', 'a@b.test', 'Asunto', 'Cuerpo')
        self.assertEqual(resultado['canal'], 'email')
