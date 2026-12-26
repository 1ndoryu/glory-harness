import contextlib
import io
import unittest

from tareas.cli import main


class CliTest(unittest.TestCase):
    def test_error_prioridad(self):
        error = io.StringIO()
        with contextlib.redirect_stderr(error):
            rc = main(['agregar', 'X', '--prioridad', 'urgente'])
        self.assertEqual(rc, 2)
        self.assertIn('error:', error.getvalue())
