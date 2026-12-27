import unittest
from suscripciones.pasarela import Pasarela
from suscripciones.repositorio import Repositorio
from suscripciones.servicio import ServicioSuscripciones

class OcultoSuscripcionesTest(unittest.TestCase):
    def setUp(self):
        self.repo = Repositorio()
        self.pasarela = Pasarela()
        self.servicio = ServicioSuscripciones(self.repo, self.pasarela)

    def test_renovar_dos_veces_el_mismo_dia_cobra_una_vez(self):
        self.servicio.crear("s1", "acme", "2025-12-01")
        self.servicio.renovar("s1", "2026-01-01")
        self.servicio.renovar("s1", "2026-01-01")
        self.assertEqual(len(self.pasarela.listar()), 1)

    def test_vigente_no_cobra(self):
        self.servicio.crear("s1", "acme", "2026-02-01")
        self.servicio.renovar("s1", "2026-01-01")
        self.assertEqual(self.pasarela.listar(), [])
        self.assertEqual(self.repo.obtener("s1").vence, "2026-02-01")

    def test_cancelada_no_renueva(self):
        self.servicio.crear("s1", "acme", "2025-12-01")
        self.repo.obtener("s1").estado = "cancelada"
        with self.assertRaises(ValueError):
            self.servicio.renovar("s1", "2026-01-01")
        self.assertEqual(self.pasarela.listar(), [])

    def test_inexistente(self):
        with self.assertRaises(KeyError):
            self.servicio.renovar("nope", "2026-01-01")
