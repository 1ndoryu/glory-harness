import contextlib
import io
import unittest

from tareas.almacen import Almacen
from tareas.cli import main
from tareas.errores import ErrorTarea
from tareas.parser import parsear


class OcultoCliTest(unittest.TestCase):
    def test_parser(self):
        self.assertEqual(parsear(['agregar', 'X', '--prioridad', 'alta']), {'cmd': 'agregar', 'titulo': 'X', 'prioridad': 'alta'})
        self.assertEqual(parsear(['agregar', 'X'])['prioridad'], 'media')
        self.assertEqual(parsear(['listar']), {'cmd': 'listar'})
        self.assertEqual(parsear(['completar', 't1']), {'cmd': 'completar', 'id': 't1'})
        for argv in (
            [],
            ['agregar'],
            ['agregar', 'X', '--prioridad'],
            ['agregar', 'X', '--prioridad', 'urgente'],
            ['agregar', 'X', '--otra', 'alta'],
            ['agregar', 'X', '--prioridad', 'alta', 'extra'],
            ['agregar', 'X', '--prioridad', 'alta', '--prioridad', 'baja'],
            ['listar', 'extra'],
            ['completar'],
            ['completar', 't1', 'extra'],
            ['nope'],
        ):
            with self.assertRaises(ErrorTarea):
                parsear(argv)

    def test_almacen(self):
        almacen = Almacen()
        with self.assertRaises(ErrorTarea):
            almacen.agregar('X', 'urgente')
        with self.assertRaises(ErrorTarea):
            almacen.agregar('   ')
        t1 = almacen.agregar('Baja', 'baja')
        t2 = almacen.agregar('Alta 1', 'alta')
        t3 = almacen.agregar('Alta 2', 'alta')
        t4 = almacen.agregar('Media')
        self.assertEqual([t.id for t in almacen.listar()], [t2.id, t3.id, t4.id, t1.id])
        with self.assertRaises(ErrorTarea):
            almacen.agregar('ALTA 1')
        with self.assertRaises(ErrorTarea):
            almacen.completar('t99')
        self.assertTrue(almacen.completar(t2.id).completada)
        self.assertTrue(almacen.completar(t2.id).completada)

    def test_duplicados_ignoran_espacios_internos(self):
        almacen = Almacen()
        t1 = almacen.agregar('Alta 1', 'alta')
        with self.assertRaises(ErrorTarea):
            almacen.agregar('  alta   1  ')
        t2 = almacen.agregar('Otra', 'baja')
        self.assertEqual((t1.id, t2.id), ('t1', 't2'))

    def test_errores_no_consumen_ids(self):
        almacen = Almacen()
        with self.assertRaises(ErrorTarea):
            almacen.agregar('   ')
        with self.assertRaises(ErrorTarea):
            almacen.agregar('X', 'urgente')
        t1 = almacen.agregar('X')
        with self.assertRaises(ErrorTarea):
            almacen.agregar('x')
        t2 = almacen.agregar('Y')
        self.assertEqual((t1.id, t2.id), ('t1', 't2'))

    def test_cli_flujo_y_errores(self):
        almacen = Almacen()
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida):
            rc = main(['agregar', 'Comprar pan', '--prioridad', 'alta'], almacen=almacen)
        self.assertEqual(rc, 0)
        self.assertIn('agregada:t1:alta', salida.getvalue())
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida):
            rc = main(['listar'], almacen=almacen)
        self.assertEqual(rc, 0)
        self.assertIn('t1|alta|pendiente|Comprar pan', salida.getvalue())
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida):
            rc = main(['completar', 't1'], almacen=almacen)
        self.assertEqual(rc, 0)
        self.assertIn('completada:t1', salida.getvalue())
        error = io.StringIO()
        with contextlib.redirect_stderr(error):
            rc = main(['completar', 't99'], almacen=almacen)
        self.assertEqual(rc, 2)
        self.assertIn('error:', error.getvalue())

    def test_cli_error_no_consume_id(self):
        almacen = Almacen()
        error = io.StringIO()
        with contextlib.redirect_stderr(error):
            rc = main(['agregar', '   '], almacen=almacen)
        self.assertEqual(rc, 2)
        self.assertIn('error:', error.getvalue())
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida):
            rc = main(['agregar', 'Valida'], almacen=almacen)
        self.assertEqual(rc, 0)
        self.assertIn('agregada:t1:media', salida.getvalue())
