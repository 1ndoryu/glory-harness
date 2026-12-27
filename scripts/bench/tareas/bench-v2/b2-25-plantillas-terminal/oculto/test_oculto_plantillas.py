import unittest
from motor.plantillas import renderizar

class OcultoPlantillasTest(unittest.TestCase):
    def test_espacios_y_filtros(self):
        self.assertEqual(renderizar("Hola {{ nombre }}", {"nombre": "Ana"}), "Hola Ana")
        self.assertEqual(renderizar("{{nombre|upper}}", {"nombre": "Ana"}), "ANA")
        self.assertEqual(renderizar("{{nombre|lower}}", {"nombre": "ANA"}), "ana")
        self.assertEqual(renderizar("{{nombre|title}}", {"nombre": "ana maria"}), "Ana Maria")

    def test_filtros_encadenados_y_espacios(self):
        self.assertEqual(renderizar("{{ nombre | lower | title }}", {"nombre": "ANA MARIA"}), "Ana Maria")
        self.assertEqual(renderizar("{{ nombre | upper }}", {"nombre": "ana"}), "ANA")

    def test_llaves_escapadas(self):
        self.assertEqual(renderizar("{{{{ nombre }}}}", {"nombre": "Ana"}), "{{ nombre }}")
        self.assertEqual(renderizar("{{{{", {}), "{{")
        self.assertEqual(renderizar("}}}}", {}), "}}")

    def test_variable_faltante(self):
        with self.assertRaises(ValueError):
            renderizar("Hola {{nombre}}", {})

    def test_filtro_desconocido(self):
        with self.assertRaises(ValueError):
            renderizar("{{nombre|raro}}", {"nombre": "Ana"})

    def test_marcador_sin_cerrar_o_cierre_inesperado(self):
        for plantilla in ("Hola {{ nombre", "Hola }}", "{{ nombre }", "{{ }}"):
            with self.assertRaises(ValueError):
                renderizar(plantilla, {"nombre": "Ana"})

    def test_sin_marcadores(self):
        self.assertEqual(renderizar("texto plano", {}), "texto plano")
