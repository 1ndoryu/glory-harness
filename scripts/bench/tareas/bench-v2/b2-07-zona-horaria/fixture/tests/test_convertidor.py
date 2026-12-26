import unittest
from datetime import datetime

from agenda.convertidor import a_utc, desde_utc


class TestConvertidor(unittest.TestCase):
    def test_utc_es_identidad(self):
        momento = datetime(2026, 1, 10, 12, 0)
        self.assertEqual(a_utc(momento, 0), momento)
        self.assertEqual(desde_utc(momento, 0), momento)


if __name__ == '__main__':
    unittest.main()
