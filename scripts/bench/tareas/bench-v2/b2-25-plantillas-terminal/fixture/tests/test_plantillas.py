import unittest
from motor.plantillas import renderizar

class PlantillasTest(unittest.TestCase):
    def test_basico(self):
        self.assertEqual(renderizar("Hola {{nombre}}", {"nombre": "Ana"}), "Hola Ana")
