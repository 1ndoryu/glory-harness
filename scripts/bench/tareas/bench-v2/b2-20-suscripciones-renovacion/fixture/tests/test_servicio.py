import unittest
from suscripciones.pasarela import Pasarela
from suscripciones.repositorio import Repositorio
from suscripciones.servicio import ServicioSuscripciones

class ServicioSuscripcionesTest(unittest.TestCase):
    def test_renovar_vencida_cobra(self):
        repo = Repositorio()
        pasarela = Pasarela()
        servicio = ServicioSuscripciones(repo, pasarela)
        servicio.crear("s1", "acme", "2025-12-01")
        servicio.renovar("s1", "2026-01-01")
        self.assertEqual(len(pasarela.listar()), 1)
        self.assertEqual(repo.obtener("s1").vence, "2026-01-31")
