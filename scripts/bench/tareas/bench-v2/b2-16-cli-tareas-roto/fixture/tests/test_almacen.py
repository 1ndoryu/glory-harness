import unittest

from tareas.almacen import Almacen
from tareas.errores import ErrorTarea


class AlmacenTest(unittest.TestCase):
    def test_prioridad_y_orden(self):
        almacen = Almacen()
        almacen.agregar('Baja', 'baja')
        almacen.agregar('Alta', 'alta')
        almacen.agregar('Media')
        self.assertEqual([t.titulo for t in almacen.listar()], ['Alta', 'Media', 'Baja'])

    def test_duplicado(self):
        almacen = Almacen()
        almacen.agregar('Comprar pan')
        with self.assertRaises(ErrorTarea):
            almacen.agregar('  comprar PAN ')
