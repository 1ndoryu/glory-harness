from .numeros import a_decimal, redondear


def importe_linea(cantidad, precio_unitario):
    return redondear(a_decimal(cantidad) * a_decimal(precio_unitario))
