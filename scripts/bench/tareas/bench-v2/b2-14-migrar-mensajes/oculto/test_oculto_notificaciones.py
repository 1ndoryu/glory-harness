import contextlib
import io
import unittest

from notificaciones.api import enviar
from notificaciones.canales import ENVIADOS, limpiar
from notificaciones.cli import main
from notificaciones.errores import ErrorNotificacion
from notificaciones.modelo import Mensaje
from notificaciones.servicio import ServicioNotificaciones


class OcultoNotificacionesTest(unittest.TestCase):
    def setUp(self):
        limpiar()

    def test_mensaje_valido(self):
        mensaje = Mensaje('email', 'a@b.test', 'Asunto', 'Cuerpo')
        self.assertEqual(mensaje.canal, 'email')
        self.assertEqual(mensaje.destinatario, 'a@b.test')

    def test_mensaje_invalido(self):
        with self.assertRaises(ErrorNotificacion):
            Mensaje('fax', 'a@b.test', 'Asunto', 'Cuerpo')
        with self.assertRaises(ErrorNotificacion):
            Mensaje('email', '   ', 'Asunto', 'Cuerpo')
        with self.assertRaises(ErrorNotificacion):
            Mensaje('email', 'a@b.test', '', 'Cuerpo')
        with self.assertRaises(ErrorNotificacion):
            Mensaje('email', 'a@b.test', 'Asunto', '   ')

    def test_mensaje_inmutable(self):
        mensaje = Mensaje('email', 'a@b.test', 'Asunto', 'Cuerpo')
        with self.assertRaises(AttributeError):
            mensaje.canal = 'sms'

    def test_rechaza_campos_no_string(self):
        casos = (
            ('email', None, 'Asunto', 'Cuerpo'),
            ('email', 123, 'Asunto', 'Cuerpo'),
            ('email', 'a@b.test', None, 'Cuerpo'),
            ('email', 'a@b.test', 'Asunto', 123),
            (None, 'a@b.test', 'Asunto', 'Cuerpo'),
        )
        for args in casos:
            with self.assertRaises(ErrorNotificacion):
                Mensaje(*args)

    def test_servicio_acepta_mensaje_y_rechaza_tupla(self):
        servicio = ServicioNotificaciones()
        resultado = servicio.enviar(Mensaje('push', 'token-1', 'Aviso', 'Contenido'))
        self.assertEqual(resultado['canal'], 'push')
        self.assertEqual(len(ENVIADOS), 1)
        with self.assertRaises(ErrorNotificacion):
            servicio.enviar(('email', 'a@b.test', 'Asunto', 'Cuerpo'))
        with self.assertRaises(ErrorNotificacion):
            servicio.enviar({'canal': 'email'})

    def test_api_rechaza_tupla(self):
        servicio = ServicioNotificaciones()
        with self.assertRaises(ErrorNotificacion):
            enviar(servicio, ('email', 'a@b.test', 'Asunto', 'Cuerpo'))

    def test_api_y_cli(self):
        servicio = ServicioNotificaciones()
        resultado = enviar(servicio, Mensaje('sms', '555', 'Hola', 'Mundo'))
        self.assertEqual(resultado['destinatario'], '555')
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida):
            rc = main(['email', 'a@b.test', 'Asunto', 'Cuerpo'])
        self.assertEqual(rc, 0)
        self.assertIn('enviado:email:a@b.test', salida.getvalue())
        error = io.StringIO()
        with contextlib.redirect_stderr(error):
            rc = main(['fax', 'a@b.test', 'Asunto', 'Cuerpo'])
        self.assertEqual(rc, 2)
        self.assertIn('error:', error.getvalue())

    def test_cli_uso_invalido(self):
        for argv in (
            ['email', 'a@b.test', 'Asunto'],
            ['email', 'a@b.test', 'Asunto', 'Cuerpo', 'extra'],
            ['email', '   ', 'Asunto', 'Cuerpo'],
        ):
            error = io.StringIO()
            with contextlib.redirect_stderr(error):
                rc = main(argv)
            self.assertEqual(rc, 2)
            self.assertIn('error:', error.getvalue())
