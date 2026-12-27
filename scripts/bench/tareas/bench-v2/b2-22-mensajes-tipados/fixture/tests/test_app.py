import unittest
from mensajes.app import enviar

class AppTest(unittest.TestCase):
    def test_enviar_bienvenida(self):
        self.assertEqual(enviar("bienvenida", {"nombre": "Ana"})["texto"], "Hola Ana, bienvenido")
