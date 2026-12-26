from .errores import ErrorTarea


def parsear(argv):
    if not argv:
        raise ErrorTarea('uso: agregar <titulo> [--prioridad alta|media|baja] | listar | completar <id>')
    cmd = argv[0]
    if cmd == 'agregar':
        if len(argv) < 2:
            raise ErrorTarea('falta titulo')
        return {'cmd': 'agregar', 'titulo': argv[1], 'prioridad': 'media'}
    if cmd == 'listar':
        if len(argv) != 1:
            raise ErrorTarea('listar no acepta argumentos')
        return {'cmd': 'listar'}
    if cmd == 'completar':
        if len(argv) != 2:
            raise ErrorTarea('completar requiere un id')
        return {'cmd': 'completar', 'id': argv[1]}
    raise ErrorTarea(f'comando desconocido: {cmd}')
