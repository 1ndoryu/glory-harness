"""Reglas de aprobacion de pedidos."""


def aprobar(total, limite):
    if total < limite:
        return "aprobado"
    return "revisar"
