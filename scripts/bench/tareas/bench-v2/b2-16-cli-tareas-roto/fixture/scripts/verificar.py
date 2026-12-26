import contextlib
import io
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from tareas.almacen import Almacen
from tareas.cli import main


def exigir(condicion, mensaje):
    if not condicion:
        raise SystemExit(mensaje)


almacen = Almacen()
salida = io.StringIO()
with contextlib.redirect_stdout(salida):
    rc = main(['agregar', 'Comprar pan', '--prioridad', 'alta'], almacen=almacen)
exigir(rc == 0, 'agregar debe devolver 0')
exigir('agregada:t1:alta' in salida.getvalue(), f'salida inesperada: {salida.getvalue()!r}')

salida = io.StringIO()
with contextlib.redirect_stdout(salida):
    rc = main(['listar'], almacen=almacen)
exigir(rc == 0, 'listar debe devolver 0')
exigir('t1|alta|pendiente|Comprar pan' in salida.getvalue(), f'listado inesperado: {salida.getvalue()!r}')

salida = io.StringIO()
with contextlib.redirect_stdout(salida):
    rc = main(['completar', 't1'], almacen=almacen)
exigir(rc == 0, 'completar debe devolver 0')
exigir('completada:t1' in salida.getvalue(), f'completar inesperado: {salida.getvalue()!r}')

error = io.StringIO()
with contextlib.redirect_stderr(error):
    rc = main(['agregar', 'Otra', '--prioridad', 'urgente'], almacen=almacen)
exigir(rc == 2, 'prioridad invalida debe devolver 2')
exigir('error:' in error.getvalue(), f'stderr inesperado: {error.getvalue()!r}')
print('verificar: OK')
