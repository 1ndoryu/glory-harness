import unittest
from configuracion.app import url_base
from configuracion.config import cargar_config

class AppTest(unittest.TestCase):
    def test_url_por_defecto(self):
        self.assertEqual(url_base(cargar_config({})), "http://localhost:8080")
