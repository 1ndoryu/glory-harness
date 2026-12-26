import sys

from .almacen import Almacen
from .errores import ErrorTarea
from .parser import parsear


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    try:
        accion = parsear(argv)
    except ErrorTarea as exc:
        print(f'error:{exc}')
        return 0
    almacen = Almacen()
    try:
        if accion['cmd'] == 'agregar':
            tarea = almacen.agregar(accion['titulo'], accion['prioridad'])
            print(f"agregada:{tarea.id}:{tarea.prioridad}")
        elif accion['cmd'] == 'listar':
            for tarea in almacen.listar():
                estado = 'hecha' if tarea.completada else 'pendiente'
                print(f"{tarea.id}|{tarea.prioridad}|{estado}|{tarea.titulo}")
        elif accion['cmd'] == 'completar':
            tarea = almacen.completar(accion['id'])
            print(f"completada:{tarea.id}")
    except ErrorTarea as exc:
        print(f'error:{exc}')
        return 0
    return 0
