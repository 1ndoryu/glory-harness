import unittest
from dataclasses import is_dataclass
from configuracion.app import url_base
from configuracion.config import Configuracion, cargar_config

class OcultoConfigTest(unittest.TestCase):
    def test_devuelve_dataclass_con_atributos(self):
        config = cargar_config({"host": "api.local", "puerto": "9000", "depuracion": True})
        self.assertTrue(is_dataclass(config))
        self.assertIsInstance(config, Configuracion)
        self.assertEqual(config.host, "api.local")
        self.assertEqual(config.puerto, 9000)
        self.assertTrue(config.depuracion)
        self.assertEqual(url_base(config), "http://api.local:9000")

    def test_puerto_invalido(self):
        for valor in (0, 65536, "abc", None):
            with self.assertRaises(ValueError):
                cargar_config({"puerto": valor})

    def test_depuracion_debe_ser_bool(self):
        with self.assertRaises(ValueError):
            cargar_config({"depuracion": "si"})

    def test_host_vacio_usa_localhost(self):
        self.assertEqual(cargar_config({"host": "  "}).host, "localhost")
