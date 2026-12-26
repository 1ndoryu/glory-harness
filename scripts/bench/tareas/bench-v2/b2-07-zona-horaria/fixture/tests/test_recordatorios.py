import unittest
from datetime import datetime

from agenda.eventos import crear_evento
from agenda.recordatorios import proximos


class TestRecordatorios(unittest.TestCase):
    def test_evento_en_utc(self):
        evento = crear_evento('e1', 'Demo', datetime(2026, 1, 10, 12, 0), 'utc')
        self.assertEqual(evento.inicio_utc, datetime(2026, 1, 10, 12, 0))
        self.assertEqual(proximos([evento], datetime(2026, 1, 10, 11, 30)), [evento])


if __name__ == '__main__':
    unittest.main()
