from .auditoria import registrar_conciliacion
from .normalizador import normalizar_monto


def conciliar(extracto, libro, tolerancia=0.01):
    raise NotImplementedError('conciliar pendiente')
