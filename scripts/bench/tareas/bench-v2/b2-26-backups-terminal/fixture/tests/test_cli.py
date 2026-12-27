import unittest
from backups.cli import main

class CliTest(unittest.TestCase):
    def test_sin_argumentos(self):
        self.assertEqual(main([]), 2)
