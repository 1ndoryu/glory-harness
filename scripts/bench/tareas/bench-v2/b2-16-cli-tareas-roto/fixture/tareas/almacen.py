from .errores import ErrorTarea
from .modelo import Tarea

PRIORIDADES = ('alta', 'media', 'baja')


class Almacen:
    def __init__(self):
        self._tareas = {}
        self._siguiente = 1

    def agregar(self, titulo, prioridad='media'):
        if not isinstance(titulo, str) or not titulo.strip():
            raise ErrorTarea('titulo vacio')
        tid = f't{self._siguiente}'
        self._siguiente += 1
        tarea = Tarea(tid, titulo.strip(), 'media')
        self._tareas[tid] = tarea
        return tarea

    def listar(self):
        return list(self._tareas.values())

    def completar(self, tid):
        tarea = self._tareas.get(tid)
        if tarea is None:
            raise ErrorTarea(f'tarea desconocida: {tid}')
        tarea.completada = True
        return tarea
