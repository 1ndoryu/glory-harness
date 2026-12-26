import unittest

from cache.auditoria import limpiar, listar
from cache.errores import ErrorCache
from cache.gestor import GestorCache
from cache.reloj import Reloj


class OcultoCacheTest(unittest.TestCase):
    def setUp(self):
        limpiar()
        self.reloj = Reloj()

    def test_constructor_invalido(self):
        for kwargs in ({'capacidad': 0}, {'capacidad': True}, {'ttl': -1}, {'ttl': True}):
            with self.assertRaises(ErrorCache):
                GestorCache(reloj=self.reloj, **kwargs)

    def test_guardar_obtener_y_metricas(self):
        cache = GestorCache(capacidad=2, ttl=10, reloj=self.reloj)
        cache.guardar('a', 1)
        cache.guardar('b', 2)
        self.assertEqual(cache.obtener('a'), 1)
        self.assertEqual(cache.obtener('x', 'defecto'), 'defecto')
        self.assertEqual(cache.metricas(), {'entradas': 2, 'aciertos': 1, 'fallos': 1, 'expulsiones': 0, 'expiraciones': 0})

    def test_lru_y_actualizacion(self):
        cache = GestorCache(capacidad=2, ttl=10, reloj=self.reloj)
        cache.guardar('a', 1)
        cache.guardar('b', 2)
        cache.obtener('a')
        cache.guardar('c', 3)
        self.assertIsNone(cache.obtener('b'))
        self.assertEqual(cache.obtener('a'), 1)
        self.assertEqual(cache.obtener('c'), 3)
        cache.guardar('a', 9)
        cache.guardar('d', 4)
        self.assertIsNone(cache.obtener('c'))
        self.assertEqual(cache.obtener('a'), 9)

    def test_expiracion_y_purga(self):
        cache = GestorCache(capacidad=2, ttl=10, reloj=self.reloj)
        cache.guardar('a', 1)
        self.reloj.avanzar(10)
        self.assertIsNone(cache.obtener('a'))
        self.assertEqual(cache.metricas()['expiraciones'], 1)
        cache.guardar('b', 2, ttl=0)
        self.assertIsNone(cache.obtener('b'))
        cache.guardar('c', 3)
        cache.guardar('d', 4)
        self.reloj.avanzar(10)
        cache.guardar('e', 5)
        self.assertEqual(cache.metricas()['entradas'], 1)
        self.assertEqual(cache.obtener('e'), 5)

    def test_invalidar_y_prefijo(self):
        cache = GestorCache(capacidad=5, ttl=60, reloj=self.reloj)
        cache.guardar('pre:a', 1)
        cache.guardar('pre:b', 2)
        cache.guardar('otra', 3)
        self.assertTrue(cache.invalidar('pre:a'))
        self.assertFalse(cache.invalidar('pre:a'))
        self.assertEqual(cache.invalidar_prefijo('pre:'), 1)
        self.assertEqual(cache.invalidar_prefijo('nada'), 0)
        self.assertEqual(cache.obtener('otra'), 3)
        with self.assertRaises(ErrorCache):
            cache.guardar('', 1)
        with self.assertRaises(ErrorCache):
            cache.invalidar_prefijo('')

    def test_auditoria(self):
        cache = GestorCache(capacidad=1, ttl=5, reloj=self.reloj)
        cache.guardar('a', 1)
        cache.guardar('b', 2)
        self.reloj.avanzar(5)
        cache.obtener('b')
        eventos = [r['evento'] for r in listar()]
        self.assertIn('cache_guardar', eventos)
        self.assertIn('cache_expulsada', eventos)
        self.assertIn('cache_expirada', eventos)
