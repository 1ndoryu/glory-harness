import unittest

from utilidades import doblar


class PruebasUtilidades(unittest.TestCase):
    def test_doblar(self):
        self.assertEqual(doblar(3), 6)


if __name__ == "__main__":
    unittest.main()
