import unittest
from dataclasses import is_dataclass
from mensajes.app import enviar
from mensajes.modelo import Mensaje
from mensajes.render import renderizar

class OcultoMensajesTest(unittest.TestCase):
    def test_render_devuelve_mensaje_tipado(self):
        mensaje = renderizar("bienvenida", {"nombre": "Ana"})
        self.assertTrue(is_dataclass(mensaje))
        self.assertIsInstance(mensaje, Mensaje)
        self.assertEqual(mensaje.tipo, "bienvenida")
        self.assertEqual(mensaje.texto, "Hola Ana, bienvenido")

    def test_reset(self):
        mensaje = renderizar("reset", {"enlace": "https://x"})
        self.assertEqual(mensaje.texto, "Restablece tu clave: https://x")

    def test_alerta(self):
        mensaje = renderizar("alerta", {"titulo": "Caida", "detalle": "Servidor"})
        self.assertEqual(mensaje.tipo, "alerta")
        self.assertEqual(mensaje.texto, "Alerta: Caida - Servidor")
        with self.assertRaises(ValueError):
            renderizar("alerta", {"titulo": "Caida"})
        with self.assertRaises(ValueError):
            renderizar("alerta", {"titulo": "", "detalle": "x"})

    def test_mensaje_inmutable_y_valida_campos(self):
        mensaje = renderizar("bienvenida", {"nombre": "Ana"})
        with self.assertRaises(AttributeError):
            mensaje.texto = "otro"
        for args in (("", "x"), ("bienvenida", ""), (None, "x"), ("bienvenida", 123)):
            with self.assertRaises(ValueError):
                Mensaje(*args)

    def test_faltan_datos(self):
        with self.assertRaises(ValueError):
            renderizar("bienvenida", {})
        with self.assertRaises(ValueError):
            renderizar("reset", {})

    def test_datos_invalidos(self):
        for datos in (None, "nombre", ["nombre"], {"nombre": ""}, {"nombre": "   "}, {"nombre": 123}):
            with self.assertRaises(ValueError):
                renderizar("bienvenida", datos)
        for datos in (None, "enlace", {"enlace": ""}, {"enlace": 123}):
            with self.assertRaises(ValueError):
                renderizar("reset", datos)

    def test_tipo_desconocido(self):
        with self.assertRaises(ValueError):
            renderizar("otro", {})

    def test_enviar_conserva_dict(self):
        self.assertEqual(enviar("bienvenida", {"nombre": "Ana"}), {"tipo": "bienvenida", "texto": "Hola Ana, bienvenido"})
