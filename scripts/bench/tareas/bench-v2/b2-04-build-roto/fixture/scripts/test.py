import sys
import unittest

suite = unittest.defaultTestLoader.discover('tests', pattern='test_*.py')
resultado = unittest.TextTestRunner(verbosity=2).run(suite)
sys.exit(0 if resultado.wasSuccessful() else 1)
