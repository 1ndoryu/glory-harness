import unittest
from datetime import datetime

from agenda.api import listar_proximos
from agenda.convertidor import a_utc, desde_utc
from agenda.eventos import crear_evento
from agenda.recordatorios import proximos
from agenda.zonas import offset_de


class TestAgendaOculto(unittest.TestCase):
    def test_convierte_offsets(self):
        local = datetime(2026, 1, 10, 10, 0)
        self.assertEqual(a_utc(local, -5), datetime(2026, 1, 10, 15, 0))
        self.assertEqual(a_utc(local, 1), datetime(2026, 1, 10, 9, 0))
        self.assertEqual(desde_utc(datetime(2026, 1, 10, 15, 0), -5), local)

    def test_evento_por_zona(self):
        evento = crear_evento('e1', 'Demo', datetime(2026, 1, 10, 10, 0), 'bogota')
        self.assertEqual(evento.inicio_utc, datetime(2026, 1, 10, 15, 0))

    def test_proximos_orden_y_limites(self):
        ahora = datetime(2026, 1, 10, 12, 0)
        e1 = crear_evento('e1', 'Tarde', datetime(2026, 1, 10, 13, 0), 'utc')
        e2 = crear_evento('e2', 'Justo', datetime(2026, 1, 10, 12, 0), 'utc')
        e3 = crear_evento('e3', 'Fuera', datetime(2026, 1, 10, 14, 0), 'utc')
        self.assertEqual([e.id for e in proximos([e1, e2, e3], ahora, 60)], ['e2', 'e1'])
        self.assertEqual(listar_proximos([e1, e2, e3], ahora, 60)[0]['id'], 'e2')

    def test_zona_desconocida(self):
        with self.assertRaises(ValueError):
            offset_de('marte')


if __name__ == '__main__':
    unittest.main()
